import re
import sys

ANSI = re.compile(r"\x1b\[[0-9;]*m")

path = sys.argv[1]
with open(path, errors="replace") as fh:
    lines = [ANSI.sub("", line) for line in fh.read().splitlines()]

if len(lines) > 400:
    selected = lines[:200] + ["... [truncated middle] ..."] + lines[-200:]
else:
    selected = lines

msg = "\n".join(selected)
msg = msg.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print(f"::error::{msg}")
