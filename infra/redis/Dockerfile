FROM redis:7-alpine

COPY start.sh /usr/local/bin/fitmentor-redis
RUN chmod 0755 /usr/local/bin/fitmentor-redis

ENTRYPOINT ["/usr/local/bin/fitmentor-redis"]
