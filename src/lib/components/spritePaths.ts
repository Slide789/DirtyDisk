/** Turns sprite rows (one char per pixel, '.' transparent) into one SVG path per colour. */
export function spritePaths(rows: string[], palette: Record<string, string>) {
  const paths: Record<string, string> = {}; // colour -> path
  rows.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      let end = x + 1;
      while (end < row.length && row[end] === ch) end++;
      if (ch !== '.') {
        const fill = palette[ch];
        paths[fill] = (paths[fill] ?? '') + `M${x} ${y}h${end - x}v1h${x - end}z`;
      }
      x = end;
    }
  });
  return Object.entries(paths).map(([fill, d]) => ({ fill, d }));
}
