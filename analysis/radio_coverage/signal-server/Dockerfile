# Time-boxed evaluation of Signal-Server (ITM / Longley-Rice) for spec 12.
# Outcome recorded in docs/decisions/0040-coverage-propagation-tool.md.
# Not used by the pipeline: the chosen engine is the numpy P.526 model.
#
# Upstream Cloud-RF/Signal-Server no longer ships source (README points to
# forks); this builds the most recently maintained fork, W3AXL/Signal-Server.
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential cmake ca-certificates curl zlib1g-dev libbz2-dev libspdlog-dev \
    && rm -rf /var/lib/apt/lists/*
RUN mkdir -p /opt/signal-server \
    && curl -fsSL https://codeload.github.com/W3AXL/Signal-Server/tar.gz/HEAD \
       | tar -xz --strip-components=1 -C /opt/signal-server
WORKDIR /opt/signal-server/build
RUN cmake ../src && make -j4 && ls -la
