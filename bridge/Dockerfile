# syntax=docker/dockerfile:1

# =============================================================================
# Stage 1: Build local XMage dependencies (Mage, Mage.Common) & bridge uber-jar
# =============================================================================
FROM maven:3.9-eclipse-temurin-17 AS builder

WORKDIR /build

# Copy root POM, local jspf-core repository, and core XMage modules
COPY pom.xml ./
COPY repository ./repository
COPY Mage ./Mage
COPY Mage.Common ./Mage.Common

# Install parent POM (-N avoids requiring unused sibling modules like Mage.Sets),
# then install Mage and Mage.Common into the local Maven cache (~/.m2)
RUN mvn -N install -B \
    && mvn -f Mage/pom.xml install -DskipTests -B \
    && mvn -f Mage.Common/pom.xml install -DskipTests -B

# Copy and package the headless Java-to-WebSocket bridge uber-jar
COPY bridge ./bridge
RUN mvn -f bridge/pom.xml package -DskipTests -B

# =============================================================================
# Stage 2: Runtime image (full JRE 17 required for SwingWorker in Mage.Common)
# =============================================================================
FROM eclipse-temurin:17-jre AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 xmage \
    && useradd --system --uid 10001 --gid xmage --no-create-home --home-dir /app --shell /usr/sbin/nologin xmage

WORKDIR /app

COPY --from=builder --chown=xmage:xmage /build/bridge/target/mage-bridge.jar /app/mage-bridge.jar

ENV MAGE_BRIDGE_BIND=0.0.0.0 \
    MAGE_BRIDGE_PORT=2061

USER xmage

EXPOSE 2061

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD ["sh", "-c", "curl -fsS -o /dev/null http://localhost:${MAGE_BRIDGE_PORT:-2061}/api/health"]

CMD ["java", "-Djava.awt.headless=true", "--add-opens=java.base/java.io=ALL-UNNAMED", "--add-opens=java.base/java.lang=ALL-UNNAMED", "--add-opens=java.base/java.util=ALL-UNNAMED", "-jar", "/app/mage-bridge.jar"]
