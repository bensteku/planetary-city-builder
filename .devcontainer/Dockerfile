FROM fedora:44

ARG USERNAME=dev
ARG USER_UID=1000
ARG USER_GID=1000
ARG RUST_TOOLCHAIN=1.100.0

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    PKG_CONFIG_PATH=/usr/lib64/pkgconfig:/usr/share/pkgconfig

RUN dnf -y install --setopt=install_weak_deps=False \
        gcc \
        gcc-c++ \
        clang \
        lld \
        pkgconf-pkg-config \
        cmake \
        make \
        git \
        curl \
        ca-certificates \
        tar \
        gzip \
        xz \
        which \
        findutils \
        procps-ng \
        python3 \
        alsa-lib-devel \
        systemd-devel \
        wayland-devel \
        wayland-protocols-devel \
        libxkbcommon-devel \
        libxkbcommon-x11-devel \
        libX11-devel \
        libXcursor-devel \
        libXi-devel \
        libXrandr-devel \
        vulkan-loader \
        vulkan-loader-devel \
        vulkan-tools \
        mesa-vulkan-drivers \
        mesa-dri-drivers \
        mesa-libEGL \
        mesa-libGL \
        xorg-x11-server-Xvfb \
    && dnf clean all

RUN groupadd --gid "${USER_GID}" "${USERNAME}" \
    && useradd --uid "${USER_UID}" --gid "${USER_GID}" -m -s /bin/bash "${USERNAME}" \
    && usermod -aG video "${USERNAME}" || true \
    && mkdir -p "${RUSTUP_HOME}" "${CARGO_HOME}/registry" "${CARGO_HOME}/git" /tmp/runtime-dev \
    && chown -R "${USER_UID}:${USER_GID}" "${RUSTUP_HOME}" "${CARGO_HOME}" /tmp/runtime-dev \
    && chmod 0700 /tmp/runtime-dev

USER ${USERNAME}

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- \
        -y \
        --profile minimal \
        --default-toolchain "${RUST_TOOLCHAIN}" \
        --component clippy,rustfmt,rust-analyzer \
        --target x86_64-pc-windows-msvc \
    && rustc --version \
    && cargo --version

WORKDIR /workspaces/planetary-city-builder
