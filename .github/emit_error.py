import re
import sys

ANSI = re.compile(r"\x1b\[[0-9;]*m")

path = sys.argv[1]
with open(path, errors="replace") as fh:
    lines = [ANSI.sub("", line) for line in fh.read().splitlines()]


def esc(text):
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


chunks = []
chunk = []
chunk_len = 0
for line in lines:
    add = len(line) + 3
    if chunk and chunk_len + add > 3500:
        chunks.append(chunk)
        chunk = []
        chunk_len = 0
    chunk.append(line)
    chunk_len += add
if chunk:
    chunks.append(chunk)

for part in chunks[:45]:
    print(f"::error::{esc(chr(10).join(part))}")
if len(chunks) > 45:
    print(f"::error::{esc(f'... truncated: {len(chunks) - 45} more chunks ({len(lines)} lines total) ...')}")
