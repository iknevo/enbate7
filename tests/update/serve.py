"""Serves the current folder on https://127.0.0.1:8443 (see release.sh)."""

import http.server
import ssl

server = http.server.ThreadingHTTPServer(
    ("127.0.0.1", 8443), http.server.SimpleHTTPRequestHandler
)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain("server.crt", "server.key")
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
