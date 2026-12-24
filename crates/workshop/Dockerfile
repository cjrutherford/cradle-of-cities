# Build from the top of the repository:
#   docker build -f crates/workshop/Dockerfile -t jank-workshop .
FROM rust:1.98.1-slim-trixie AS build
WORKDIR /code
COPY . .
RUN cargo build --release --locked -p workshop

FROM debian:trixie-slim
RUN useradd --system --uid 10001 workshop \
  && install -d -o workshop /files
COPY --from=build /code/target/release/workshop /usr/local/bin/workshop
USER workshop
ENV WORKSHOP_LISTEN=0.0.0.0:8787 WORKSHOP_FILES=/files
VOLUME /files
EXPOSE 8787
CMD ["workshop"]
