FROM mcr.microsoft.com/devcontainers/rust:1-bookworm

USER vscode
RUN curl -fsSL https://claude.ai/install.sh | bash
ENV PATH="/home/vscode/.local/bin:${PATH}"
