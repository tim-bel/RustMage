//! CLI entry point for `mage-migrator`.

use clap::{Parser, ValueEnum};
use mage_migrator::{run_migration, verify_output_dir, MigrationConfig, OutputFormat};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliFormat {
    Json,
    Toml,
}

#[derive(Debug, Parser)]
#[command(
    name = "mage-migrator",
    about = "Parallel migrator converting XMage Java cards (Mage.Sets) into mage-dsl TOML/JSON"
)]
struct Args {
    /// Root directory of the XMage repository containing `Mage.Sets/` and `Mage/`.
    #[arg(long, default_value = ".")]
    xmage_root: PathBuf,

    /// Output directory where migrated bundles and `migration_report.json` are written.
    #[arg(long, default_value = "data/sets")]
    output_dir: PathBuf,

    /// Output bundle format (`json` for fast sharded JSON, `toml` for sharded TOML).
    #[arg(long, value_enum, default_value_t = CliFormat::Json)]
    format: CliFormat,

    /// Optional limit on card files to migrate (omit to migrate all 33k+ cards).
    #[arg(long)]
    limit: Option<usize>,

    /// Run `mage_dsl::verify_card_pool` on the output directory after migration.
    #[arg(long, default_value_t = true)]
    verify: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let config = MigrationConfig {
        xmage_root: args.xmage_root,
        output_dir: args.output_dir.clone(),
        format: match args.format {
            CliFormat::Json => OutputFormat::ShardedJson,
            CliFormat::Toml => OutputFormat::ShardedToml,
        },
        limit: args.limit,
    };

    match run_migration(&config) {
        Ok(report) => {
            println!(
                "Migrated {}/{} Java cards (+{} basic lands) across {} sets ({} printings) in {} ms",
                report.total_cards_migrated,
                report.total_java_files_scanned,
                report.basic_lands_migrated,
                report.total_sets_indexed,
                report.total_printings_indexed,
                report.duration_ms
            );
            println!(
                "Tiers: Tier1={} ({:.2}%), Tier2={} ({:.2}%), Tier3={} ({:.2}%), Failures={}",
                report.tier1_count,
                report.tier1_pct,
                report.tier2_count,
                report.tier2_pct,
                report.tier3_count,
                report.tier3_pct,
                report.parse_failures
            );

            if args.verify {
                match verify_output_dir(&args.output_dir) {
                    Ok(vrep) => {
                        println!(
                            "Verified {} cards across {} sets: {} errors, {} warnings, {} Rhai scripts compiled",
                            vrep.total_cards,
                            vrep.total_sets,
                            vrep.errors.len(),
                            vrep.warnings.len(),
                            vrep.scripts_compiled
                        );
                        if !vrep.is_ok() {
                            for err in vrep.errors.iter().take(20) {
                                eprintln!(
                                    "  [ERROR] {} ({}) [{}]: {}",
                                    err.card_name, err.card_id, err.check, err.message
                                );
                            }
                            return ExitCode::FAILURE;
                        }
                    }
                    Err(e) => {
                        eprintln!("Verification failed to load output dir: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Migration failed: {e}");
            ExitCode::FAILURE
        }
    }
}
