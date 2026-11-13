#!/usr/bin/env python3
"""Bundle index.html + main.js + three.js into one file that opens by double-click (no server)."""
import base64, pathlib
here = pathlib.Path(__file__).parent
html = (here / 'index.html').read_text()
three = base64.b64encode((here / 'vendor/three.module.min.js').read_bytes()).decode()
main = (here / 'main.js').read_text().replace('</script', '<\\/script')
html = html.replace('"three": "./vendor/three.module.min.js"', f'"three": "data:text/javascript;base64,{three}"')
html = html.replace('<script type="module" src="./main.js"></script>', f'<script type="module">\n{main}\n</script>')
(here / 'rift-walker-standalone.html').write_text(html)
print('wrote rift-walker-standalone.html')
