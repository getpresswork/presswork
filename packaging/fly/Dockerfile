ARG VERSION=latest
FROM ghcr.io/getpresswork/presswork-server:${VERSION}

USER root
COPY entrypoint.sh /usr/local/bin/fly-entrypoint
RUN chmod 0755 /usr/local/bin/fly-entrypoint
ENTRYPOINT ["/usr/local/bin/fly-entrypoint"]
CMD ["serve"]