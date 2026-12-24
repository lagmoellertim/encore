"""Stands in for GitHub's release page: answers every path that ends in latest.json with the manifest, and serves the packages.

Usage: release-page.py <folder with latest.json, the packages, site.crt and site.key>
HTTPS on port 443 (github.com, by the hosts file) and plain HTTP on port 8123 (the packages' addresses).
"""

import functools
import http.server
import ssl
import sys
import threading


class Page(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path):
        if path.split("?")[0].endswith("/latest.json"):
            path = "/latest.json"
        return super().translate_path(path)


folder = sys.argv[1]
handler = functools.partial(Page, directory=folder)
plain = http.server.ThreadingHTTPServer(("127.0.0.1", 8123), handler)
threading.Thread(target=plain.serve_forever, daemon=True).start()
secure = http.server.ThreadingHTTPServer(("127.0.0.1", 443), handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(f"{folder}/site.crt", f"{folder}/site.key")
secure.socket = context.wrap_socket(secure.socket, server_side=True)
secure.serve_forever()
