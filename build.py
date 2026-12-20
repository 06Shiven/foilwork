"""Bundle an already-built Rust WASM release into a standalone HTML file."""
import base64
from pathlib import Path

root = Path(__file__).resolve().parent
binary = root / "target/wasm32-unknown-unknown/release/foilwork.wasm"
page = (root / "workspace.html").read_text(encoding="utf-8")
page = page.replace("/* STYLES */", (root / "editor.css").read_text(encoding="utf-8"))
page = page.replace("/* SCRIPT */", (root / "browser.js").read_text(encoding="utf-8"))
page = page.replace("__WASM__", base64.b64encode(binary.read_bytes()).decode("ascii"))
(root / "index.html").write_text(page, encoding="utf-8")
print("Built index.html")
