FROM python:3.12-slim

WORKDIR /app
COPY apps/mcp-demo/server.py ./server.py

ENV MCP_HOST=0.0.0.0
ENV MCP_PORT=8091

EXPOSE 8091

HEALTHCHECK --interval=10s --timeout=5s --start-period=5s --retries=6 \
  CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8091/health')"

CMD ["python", "server.py"]
