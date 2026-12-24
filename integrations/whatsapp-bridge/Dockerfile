# WhatsApp bridge for Homy: links a spare WhatsApp number as a device. See README.md.
FROM golang:1.26-bookworm AS build
WORKDIR /src
COPY go.mod go.sum ./
RUN go mod download
COPY *.go ./
RUN CGO_ENABLED=1 go build -trimpath -ldflags "-s -w" -o /whatsapp-bridge .

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /data bridge && mkdir -p /data && chown bridge /data
COPY --from=build /whatsapp-bridge /usr/local/bin/whatsapp-bridge
USER bridge
ENV BRIDGE_DATA=/data BRIDGE_ADDR=:8080
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD ["/usr/local/bin/whatsapp-bridge", "-health"]
ENTRYPOINT ["/usr/local/bin/whatsapp-bridge"]
