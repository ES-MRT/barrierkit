async function builder(family) {
  const STYLE = { 300: 'Light', 400: 'Regular', 500: 'Medium', 600: 'Semi Bold', 700: 'Bold', 800: 'Extra Bold' };
  for (const style of [...Object.values(STYLE), 'Italic']) await figma.loadFontAsync({ family, style });
  const rgb = c => ({ r: parseInt(c.slice(2, 4), 16) / 255, g: parseInt(c.slice(4, 6), 16) / 255, b: parseInt(c.slice(6, 8), 16) / 255 });
  const alpha = c => parseInt(c.slice(0, 2), 16) / 255;
  const rgba = c => Object.assign(rgb(c), { a: alpha(c) });
  const size = (n, w, h) => n.resize(Math.max(w, .01), Math.max(h, .01));
  const B = { STYLE, rgba, components: {}, images: {}, svgs: {}, variables: {}, styles: {}, pending: [], links: [], drift: [] };

  B.paint = c => B.variables[c]
    ? figma.variables.setBoundVariableForPaint({ type: 'SOLID', color: rgb(c), opacity: 1 }, 'color', B.variables[c])
    : { type: 'SOLID', color: rgb(c), opacity: alpha(c) };

  B.frame = (n, d) => {
    size(n, d.b[2], d.b[3]);
    n.fills = d.f ? [B.paint(d.f)] : [];
    n.clipsContent = !!(d.cl || d.sc);
    if (d.gr) n.fills = [{ type: 'GRADIENT_LINEAR', gradientTransform: [[0, 1, 0], [-1, 0, 1]], gradientStops: d.gr.map((c, i) => ({ position: i, color: rgba(c) })) }];
    if (d.gd) {
      const a = (d.gd[1] + 90) * Math.PI / 180, x = Math.cos(a), y = Math.sin(a);
      const kind = {
        L: { type: 'GRADIENT_LINEAR', gradientTransform: [[x, y, .5 - .5 * (x + y)], [-y, x, .5 + .5 * (y - x)]] },
        R: { type: 'GRADIENT_RADIAL', gradientTransform: [[1, 0, 0], [0, 1, 0]] },
        C: { type: 'GRADIENT_ANGULAR', gradientTransform: [[0, -1, 1], [1, 0, 0]] },
      }[d.gd[0]];
      n.fills = [Object.assign(kind, { gradientStops: d.gd[2] })];
    }
    if (d.r) {
      if (Array.isArray(d.r)) [n.topLeftRadius, n.topRightRadius, n.bottomRightRadius, n.bottomLeftRadius] = d.r;
      else n.cornerRadius = d.r;
      if (d.sm) n.cornerSmoothing = d.sm;
    }
    if (d.bd) {
      const [color, width, align] = d.bd[0];
      n.strokes = [B.paint(color)];
      n.strokeAlign = { I: 'INSIDE', O: 'OUTSIDE', C: 'CENTER' }[align];
      if (Array.isArray(width)) [n.strokeTopWeight, n.strokeRightWeight, n.strokeBottomWeight, n.strokeLeftWeight] = width;
      else n.strokeWeight = width;
    }
    if (d.sh) n.effects = d.sh.map(s => ({ type: s[5] === 'I' ? 'INNER_SHADOW' : 'DROP_SHADOW', offset: { x: s[0], y: s[1] }, radius: s[2], spread: s[3], color: rgba(s[4]), visible: true, blendMode: 'NORMAL' }));
    if (d.gl) {
      n.fills = [{ type: 'SOLID', color: { r: 1, g: 1, b: 1 }, opacity: .62 }];
      n.strokes = [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, opacity: .13 }];
      n.strokeAlign = 'OUTSIDE';
      n.strokeWeight = 1;
      n.effects = [
        { type: 'INNER_SHADOW', offset: { x: 0, y: 0 }, radius: 5, spread: 0, color: { r: 0, g: 0, b: 0, a: .07 }, visible: true, blendMode: 'NORMAL' },
        { type: 'BACKGROUND_BLUR', radius: 12, visible: true },
      ];
    }
    if (d.sc) n.overflowDirection = 'VERTICAL';
  };

  B.text = d => {
    const t = figma.createText();
    t.name = d.n;
    let all = '';
    const runs = [];
    for (const r of d.s) { const i = all.length; all += r[0]; runs.push([i, all.length, r]); }
    const chars = [...Array(all.length)].map((_, i) => all[i]);
    for (const c of new Set(d.br || [])) {
      if (c > 0 && chars[c - 1] !== '\n') { if (chars[c - 1] === ' ') chars[c - 1] = '\u2028'; else chars[c] = '\u2028' + chars[c]; }
    }
    const at = [0];
    for (const c of chars) at.push(at[at.length - 1] + c.length);
    t.fontName = { family, style: 'Regular' };
    t.characters = chars.join('') || ' ';
    for (const [i, j, r] of runs) {
      const p = at[i], q = at[j];
      if (q <= p) continue;
      t.setRangeFontName(p, q, { family, style: r[6] ? 'Italic' : STYLE[r[2]] || 'Regular' });
      t.setRangeFontSize(p, q, r[1]);
      t.setRangeFills(p, q, [B.paint(r[3])]);
      if (r[4]) t.setRangeLetterSpacing(p, q, { unit: 'PIXELS', value: r[4] });
      if (r[5]) t.setRangeTextDecoration(p, q, 'UNDERLINE');
    }
    t.lineHeight = { unit: 'PIXELS', value: d.lh };
    t.textAlignHorizontal = { L: 'LEFT', S: 'LEFT', C: 'CENTER', R: 'RIGHT', E: 'RIGHT', J: 'JUSTIFIED' }[d.al] || 'LEFT';
    if (runs.length === 1) {
      const r = runs[0][2], style = B.styles[[r[1], r[2], d.lh].join('/')];
      if (style && !r[4] && !r[5] && !r[6]) B.pending.push(t.setTextStyleIdAsync(style));
    }
    let x = d.b[0];
    if (d.tr) {
      t.textAutoResize = 'NONE';
      t.resize(d.b[2] + 1, d.lh * d.tr);
      t.textTruncation = 'ENDING';
      t.maxLines = d.tr;
    } else {
      t.textAutoResize = 'WIDTH_AND_HEIGHT';
      if (d.lw != null) {
        x += t.textAlignHorizontal === 'LEFT' ? d.ll : t.textAlignHorizontal === 'RIGHT' ? d.ll + d.lw - t.width : d.ll + (d.lw - t.width) / 2;
        const off = t.width - d.lw;
        if (Math.abs(off) > 3) B.drift.push([d.n.slice(0, 40), Math.round(off)]);
      }
    }
    return [t, x, d.b[1]];
  };

  B.node = (d, parent) => {
    let n, x = d.b[0], y = d.b[1];
    if (d.k === 'T') [n, x, y] = B.text(d);
    else if (d.k === 'C') {
      if (!B.components[d.id]) throw new Error('missing component ' + d.id);
      n = B.components[d.id].createInstance();
      n.name = d.n;
    } else if (d.k === 'V') {
      if (!B.svgs[d.v]) throw new Error('missing vector ' + d.v);
      n = figma.createNodeFromSvg(B.svgs[d.v]);
      n.name = d.n;
      n.fills = [];
      n.clipsContent = false;
    } else if (d.k === 'I') {
      if (!B.images[d.i]) throw new Error('missing image ' + d.i);
      n = figma.createRectangle();
      n.name = d.n;
      size(n, d.b[2], d.b[3]);
      n.fills = [{ type: 'IMAGE', scaleMode: 'FILL', imageHash: B.images[d.i] }];
    } else {
      n = figma.createFrame();
      n.name = d.n;
      B.frame(n, d);
      for (const c of d.c || []) B.node(c, n);
    }
    if (d.esc) n.rescale(d.esc);
    if (d.o != null) n.opacity = d.o;
    if (d.go || d.open || d.back || d.close) B.links.push([n, d]);
    parent.appendChild(n);
    n.x = x;
    n.y = y;
    return n;
  };

  B.component = (o, section) => {
    const c = figma.createComponent(), w = o.w;
    c.name = o.n;
    if (w.k === 'V') {
      if (!B.svgs[w.v]) throw new Error('missing vector ' + w.v);
      size(c, w.b[2], w.b[3]);
      c.fills = [];
      c.clipsContent = false;
      const v = figma.createNodeFromSvg(B.svgs[w.v]);
      v.fills = [];
      v.clipsContent = false;
      for (const child of [...v.children]) c.appendChild(child);
      v.remove();
    } else {
      B.frame(c, w);
      for (const child of w.c || []) B.node(child, c);
    }
    section.appendChild(c);
    B.components[o.id] = c;
    return c;
  };

  return B;
}
