FROM nginx:1.27-alpine

COPY apps/console/index.html apps/console/app.js apps/console/styles.css /usr/share/nginx/html/
COPY apps/console/demo /usr/share/nginx/html/demo
COPY apps/console/nginx.conf /etc/nginx/conf.d/default.conf

HEALTHCHECK --interval=15s --timeout=3s --retries=5 \
    CMD wget -qO- http://127.0.0.1/health || exit 1

EXPOSE 80
