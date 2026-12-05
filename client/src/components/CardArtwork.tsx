import { useEffect, useRef, useState } from 'react';
import { transport, type ConnectionMode } from '../services/clientTransport';

const RETRY_DELAYS_MS = [1200, 2500, 5000] as const;
const FAILURE_TTL_MS = 60_000;

// Expire permanently-failed URLs after FAILURE_TTL_MS so transient backend hiccups recover automatically
const failedImageExpiry = new Map<string, number>();

function isRecentlyFailed(url: string): boolean {
  const expiresAt = failedImageExpiry.get(url);
  if (expiresAt === undefined) return false;
  if (Date.now() >= expiresAt) {
    failedImageExpiry.delete(url);
    return false;
  }
  return true;
}

export interface CardArtworkProps {
  name: string;
  setCode?: string | null;
  collectorNumber?: string | null;
  variant?: 'tile' | 'inspector' | 'stack';
  eager?: boolean;
  className?: string;
}

export function CardArtwork({
  name,
  setCode,
  collectorNumber,
  variant = 'tile',
  eager = false,
  className = '',
}: CardArtworkProps) {
  const [mode, setMode] = useState<ConnectionMode>(() => transport.getMode());
  const url =
    mode === 'demo'
      ? null
      : transport.buildCardImageUrl({
          name,
          set_code: setCode,
          collector_number: collectorNumber,
        });

  const [prevUrl, setPrevUrl] = useState<string | null>(url);
  const [attempt, setAttempt] = useState(0);
  const [status, setStatus] = useState<'loading' | 'retrying' | 'loaded' | 'error'>(() =>
    !url || isRecentlyFailed(url) ? 'error' : 'loading'
  );
  const imgRef = useRef<HTMLImageElement>(null);

  // Synchronously reset state during render when `url` changes so a post-render
  // useEffect can never clobber an already-fired synchronous memory-cache onLoad.
  if (url !== prevUrl) {
    setPrevUrl(url);
    setAttempt(0);
    setStatus(!url || isRecentlyFailed(url) ? 'error' : 'loading');
  }

  useEffect(() => {
    return transport.onStatus((_st, nextMode) => {
      setMode(nextMode);
    });
  }, []);

  const effectiveSrc =
    url && attempt > 0
      ? `${url}${url.includes('?') ? '&' : '?'}_retry=${attempt}`
      : url;

  // Instantly mark already-cached images as loaded even if onLoad fired before/without listener
  useEffect(() => {
    if (
      status === 'loading' &&
      url &&
      imgRef.current &&
      imgRef.current.complete &&
      imgRef.current.naturalWidth > 0
    ) {
      failedImageExpiry.delete(url);
      setStatus('loaded');
    }
  }, [effectiveSrc, status, url]);

  // Staggered backoff retry timer when a transient error occurs
  useEffect(() => {
    if (status !== 'retrying' || !url) return;
    const baseDelay = RETRY_DELAYS_MS[attempt] ?? RETRY_DELAYS_MS[RETRY_DELAYS_MS.length - 1];
    const jitter = Math.floor(Math.random() * 250);
    const timer = window.setTimeout(() => {
      setAttempt((prev) => prev + 1);
      setStatus('loading');
    }, baseDelay + jitter);
    return () => window.clearTimeout(timer);
  }, [status, attempt, url]);

  if (!url || !effectiveSrc || status === 'error') {
    return null;
  }

  const sizeAttrs =
    variant === 'inspector'
      ? { width: 244, height: 340 }
      : variant === 'stack'
      ? { width: 28, height: 39 }
      : { width: 140, height: 88 };

  const isLoadingVisual = status === 'loading' || status === 'retrying';

  return (
    <div
      className={`card-art-frame card-art-${variant} ${
        status === 'loaded' ? 'is-loaded' : 'is-loading'
      } ${className}`.trim()}
    >
      {status !== 'retrying' ? (
        <img
          ref={imgRef}
          key={`${url}#${attempt}`}
          src={effectiveSrc}
          alt={name}
          width={sizeAttrs.width}
          height={sizeAttrs.height}
          loading={eager ? undefined : 'lazy'}
          decoding="async"
          onLoad={() => {
            failedImageExpiry.delete(url);
            setStatus('loaded');
          }}
          onError={() => {
            if (attempt < RETRY_DELAYS_MS.length) {
              setStatus('retrying');
            } else {
              failedImageExpiry.set(url, Date.now() + FAILURE_TTL_MS);
              setStatus('error');
            }
          }}
        />
      ) : null}
      {isLoadingVisual ? <span className="sr-only" aria-hidden="true" /> : null}
    </div>
  );
}
