"""A fake GitHub for the update tests of the release workflow: it serves one release, whose
only file is the given one, listed with its real size and GitHub's kind of SHA-256 digest,
and downloaded as GitHub does it (a redirect to a file host). It listens on a free port of
127.0.0.1 and writes the port into a file once it is ready.

Usage: python3 fake-github.py <port file> <tag> <release file>
"""

import hashlib
import http.server
import json
import os
import sys

REPOSITORY_ID = 1484461827

port_file, tag, path = sys.argv[1:4]
name = os.path.basename(path)
with open(path, "rb") as source:
    data = source.read()
release = {
    "tag_name": tag,
    "draft": False,
    "prerelease": False,
    "assets": [
        {
            "id": 1,
            "name": name,
            "size": len(data),
            "digest": "sha256:" + hashlib.sha256(data).hexdigest(),
        }
    ],
}


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == f"/repositories/{REPOSITORY_ID}/releases/latest":
            body = json.dumps(release).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path == f"/repositories/{REPOSITORY_ID}/releases/assets/1":
            self.send_response(302)
            self.send_header("Location", f"/download/{name}")
            self.send_header("Content-Length", "0")
            self.end_headers()
        elif self.path == f"/download/{name}":
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        else:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()

    def log_message(self, format, *args):
        sys.stderr.write("fake GitHub: " + (format % args) + "\n")


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
with open(port_file + ".part", "w") as out:
    out.write(str(server.server_address[1]))
os.replace(port_file + ".part", port_file)
server.serve_forever()
