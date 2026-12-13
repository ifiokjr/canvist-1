# canvist website: pure-Rust LeptosKit 0.5.0 SSR + Wasm islands binary on
# distroless Debian (no Astro, Deno, Node, or Caddy).
#
# Build from the repository root, which the Cargo workspace and docs need:
#
#   docker build --file website/Dockerfile --tag canvist-website .
#
# On LeptosKit Cloud, `website/leptoskit.toml` sets `context = ".."` and
# `dockerfile = "website/Dockerfile"` so the builder packs the repository root.

FROM rust:1.96.0-slim-trixie AS build
WORKDIR /src

# The image's toolchain is the one `rust-toolchain.toml` pins; naming it
# stops rustup from installing the toolchain file's editor components.
ENV RUSTUP_TOOLCHAIN=1.96.0 \
	CARGO_TERM_COLOR=never \
	CARGO_INCREMENTAL=0 \
	CARGO_PROFILE_RELEASE_STRIP=symbols

ARG LEPTOSKIT_VERSION=0.5.0
ARG ESBUILD_VERSION=0.27.2

# Install `wasm-opt` (binaryen), `curl`, and `ca-certificates`, then fetch the
# SHA-256-verified `lk` CLI and standalone `esbuild` binary for this arch.
RUN apt-get update \
	&& apt-get install -y --no-install-recommends binaryen ca-certificates curl \
	&& rm -rf /var/lib/apt/lists/* \
	&& rustup target add wasm32-unknown-unknown \
	&& case "$(uname -m)" in \
		x86_64) \
			lk_target=x86_64-unknown-linux-musl; \
			lk_sha=df94466aae1d152ccefee97aff285e577f48298e5145a531d5d8d3b426beb3ab; \
			es_pkg=linux-x64; \
			es_sha=4ac0a36a8573ef6b612263661e7c77343a38789485344e1875cf33a498292310 ;; \
		aarch64 | arm64) \
			lk_target=aarch64-unknown-linux-musl; \
			lk_sha=976e184040154128a653ba13a6a419826c3aaf3ea8cfa8b85fc7571046a9587d; \
			es_pkg=linux-arm64; \
			es_sha=c9e85311c05560f3659902c605434a890c47bc2b18a740ef21661e4968543824 ;; \
		*) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;; \
	esac \
	&& curl -fsSL --retry 5 --retry-all-errors -o /tmp/lk.tar.gz \
		"https://github.com/leptoskit/leptoskit/releases/download/v${LEPTOSKIT_VERSION}/leptoskit-${lk_target}-v${LEPTOSKIT_VERSION}.tar.gz" \
	&& echo "${lk_sha}  /tmp/lk.tar.gz" | sha256sum --check --strict \
	&& tar -xzf /tmp/lk.tar.gz -C /usr/local/bin lk \
	&& chmod +x /usr/local/bin/lk \
	&& rm /tmp/lk.tar.gz \
	&& curl -fsSL --retry 5 --retry-all-errors -o /tmp/esbuild.tgz \
		"https://registry.npmjs.org/@esbuild/${es_pkg}/-/${es_pkg}-${ESBUILD_VERSION}.tgz" \
	&& echo "${es_sha}  /tmp/esbuild.tgz" | sha256sum --check --strict \
	&& tar -xzf /tmp/esbuild.tgz -C /opt \
	&& mv /opt/package "/opt/esbuild-${ESBUILD_VERSION}" \
	&& ln -s "/opt/esbuild-${ESBUILD_VERSION}/bin/esbuild" /usr/local/bin/esbuild \
	&& rm /tmp/esbuild.tgz

COPY . .

# Compile both the native SSR server binary and the optimized, precompressed
# `wasm32` island bundle in one LeptosKit pass, then collect only the runtime
# content files the server reads at startup.
RUN (cd website && lk build --release --platform web) \
	&& cp target/release/canvist-website /usr/local/bin/canvist-website \
	&& mkdir -p /app/dist /app/content/docs /app/content/assets /app/content/website/src/content \
	&& cp -a website/dist/. /app/dist/ \
	&& cp -a docs/src /app/content/docs/src \
	&& cp -a assets/brand /app/content/assets/brand \
	&& cp changelog.md /app/content/changelog.md \
	&& cp -a website/src/content/changelog /app/content/website/src/content/changelog \
	&& for dir in crates/* packages/*; do \
		for name in readme.md README.md; do \
			if [ -f "${dir}/${name}" ]; then \
				mkdir -p "/app/content/${dir}" \
				&& cp "${dir}/${name}" "/app/content/${dir}/${name}"; \
			fi; \
		done; \
	done \
	&& rm -rf target

# Match Debian 13 (trixie) glibc from the builder; distroless ships CA roots
# and the `nonroot` user (65532:65532) without a shell or package manager.
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /usr/local/bin/canvist-website /usr/local/bin/canvist-website
COPY --from=build /app/dist /app/dist
COPY --from=build /app/content /app/content
# Numeric UID:GID satisfies Kubernetes PodSecurity `runAsNonRoot: true`.
USER 65532:65532
ENV CANVIST_LOG_FORMAT=json \
	CANVIST_CONTENT_ROOT=/app/content \
	LEPTOSKIT_SITE_ROOT=/app/dist \
	PORT=8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/canvist-website"]
