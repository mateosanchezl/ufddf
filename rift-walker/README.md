# Rift Walker

A small three.js web app for walking around **The Verdant Crossing**, an original
three-lane fantasy battleground. Everything is generated in code: no models or textures to download.

- Two corner sanctums: **Dawn** (blue, bottom-left) and **Dusk** (red, top-right). Each has a fountain, a core crystal and inhibitor shrines.
- Three lanes (Highroad, Heartpath and Lowroad), each with three towers per side.
- **The Silverrun**, a diagonal river you can wade through, with two raised stone arenas: the Echo Pit and the Ember Pit.
- Two mirrored jungles, the Dawn Wilds and the Dusk Wilds, with rock and forest walls, winding paths, glowing mushroom camps and fireflies.
- Tall-grass brush that sways in the wind and makes you see-through while you're inside it.
- Minion waves that march down every lane every 30 seconds.
- A live minimap. Click it to blink to that spot.

## Run it

**Easiest:** open `rift-walker-standalone.html` (double-click it). It's one self-contained file with three.js built in, so it needs no server and no internet. To rebuild it after editing the code, run `python3 build-standalone.py`.

**From source:**

Browsers block ES modules on `file://` pages, so serve the folder over HTTP:

```bash
cd rift-walker
python3 -m http.server 8000
# then open http://localhost:8000
```

(`npx serve` or any other static server also works.) three.js r170 is included in `vendor/`, so
no internet connection or build step is needed.

## Controls

| Input | Action |
| --- | --- |
| `W` `A` `S` `D` / arrow keys | Move (relative to the camera) |
| `Shift` | Sprint |
| `Space` | Jump |
| Right-click / right-drag on the ground | Walk to that point |
| Left-drag | Orbit the camera |
| Mouse wheel | Zoom |
| `Q` / `E` | Rotate the camera |
| `C` | Switch between the third-person and top-down cameras |
| Click the minimap | Blink there |
| `R` | Return to the Dawn fountain |
| `H` | Show or hide the help panel |
