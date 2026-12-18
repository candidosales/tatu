"""Renders the mails in an e2e mails.jsonl as a phone inbox lists them:
sender, subject and the gray preheader, newest first, cut at phone width.
Usage: inbox.py <mails.jsonl> <out.html>"""
import html, json, re, sys

mails = [m["body"] for m in map(json.loads, open(sys.argv[1])) if "subject" in m["body"]]
rows = []
for m in reversed(mails):
    pre = re.search(r'overflow:hidden">([^<]*)</div>', m["html"])
    rows.append(
        f'<div class="row"><div class="av">T</div><div class="b"><b>Tatu</b>'
        f'<div class="s">{html.escape(m["subject"])}</div>'
        f'<div class="p">{pre.group(1) if pre else ""}</div></div></div>'
    )
open(sys.argv[2], "w").write("""<!doctype html><meta charset="utf-8"><style>
body{margin:0;padding:12px;background:#1b1b1d;font:15px -apple-system,Roboto,sans-serif;color:#ddd;width:396px}
.row{display:flex;gap:14px;background:#202124;border-radius:14px;padding:12px 14px;margin:6px 0}
.av{flex:none;width:40px;height:40px;border-radius:50%;background:#1a73e8;color:#fff;display:grid;place-items:center;font-size:20px}
.b{min-width:0;flex:1}b{font-weight:500;font-size:16px;color:#fff}
.s,.p{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-top:3px}.p{color:#9a9a9a;font-size:14px}
</style>""" + "".join(rows))
