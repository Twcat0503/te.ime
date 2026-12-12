# Linux 開發／驗證環境：Rust core + IBus / Fcitx5 frontends。
# Ubuntu 24.04 = 最低支援基準（IBus 1.5.29、Fcitx5 5.1.7、GTK 4.14、CMake 3.28）。
# 這是建置用映像，不是發佈映像，因此不做 multi-stage。
FROM ubuntu:24.04

COPY scripts/linux-deps.sh /tmp/linux-deps.sh
RUN sh /tmp/linux-deps.sh && rm -rf /var/lib/apt/lists/* /tmp/linux-deps.sh

USER ubuntu
WORKDIR /home/ubuntu
ENV PATH=/home/ubuntu/.cargo/bin:$PATH \
    CARGO_TARGET_DIR=/home/ubuntu/target \
    CARGO_BUILD_JOBS=4 \
    BUILD_DIR=/home/ubuntu/build

COPY --chown=ubuntu:ubuntu rust-toolchain.toml /tmp/toolchain/rust-toolchain.toml
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain none \
 && cd /tmp/toolchain && rustup toolchain install && rustc --version \
 && cargo install cbindgen --locked --version 0.29.4 \
 && rm -rf /home/ubuntu/.cargo/registry \
 && mkdir -p /home/ubuntu/.cargo/registry /home/ubuntu/target /home/ubuntu/build

WORKDIR /src/te.ime
CMD ["sh", "scripts/linux-check.sh"]
