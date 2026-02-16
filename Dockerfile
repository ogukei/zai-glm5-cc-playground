FROM mcr.microsoft.com/devcontainers/rust:1-bookworm

USER vscode
RUN curl -fsSL https://claude.ai/install.sh | bash
ENV PATH="/home/vscode/.local/bin:${PATH}"

WORKDIR /workspace
COPY --chown=vscode:vscode . .
RUN cargo build --release

ENTRYPOINT ["./target/release/zai-glm5-cli"]
