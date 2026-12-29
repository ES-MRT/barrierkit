async function mount(DATA) {
  await figma.loadAllPagesAsync();
  const page = figma.root.children.find(p => p.name === DATA.page) || figma.createPage();
  page.name = DATA.page;
  await figma.setCurrentPageAsync(page);
  const before = [...page.children], old = before.filter(n => n.getPluginData('mockup'));
  await figma.saveVersionHistoryAsync('Before updating ' + DATA.page);
  const own = n => { n.setPluginData('mockup', '1'); return n; };
  try {
    const B = await builder(DATA.font || 'Inter');
    B.svgs = DATA.svgs || {};
    for (const [k, png] of Object.entries(DATA.images || {})) B.images[k] = figma.createImage(figma.base64Decode(png)).hash;

    if ((DATA.colors || []).length) {
      const name = DATA.page + ' colors';
      const set = (await figma.variables.getLocalVariableCollectionsAsync()).find(c => c.name === name) || figma.variables.createVariableCollection(name);
      const have = {};
      for (const id of set.variableIds) { const v = await figma.variables.getVariableByIdAsync(id); have[v.name] = v; }
      for (const [hex, label, scopes] of DATA.colors) {
        const v = have[label] || figma.variables.createVariable(label, set, 'COLOR');
        v.scopes = scopes;
        v.setValueForMode(set.modes[0].modeId, B.rgba(hex));
        B.variables[hex] = v;
      }
    }
    if ((DATA.texts || []).length) {
      const have = {};
      for (const s of await figma.getLocalTextStylesAsync()) have[s.name] = s;
      for (const [label, points, weight, line] of DATA.texts) {
        const s = have[label] || figma.createTextStyle();
        s.name = label;
        s.fontName = { family: DATA.font || 'Inter', style: { 400: 'Regular', 500: 'Medium', 600: 'Semi Bold', 700: 'Bold' }[weight] };
        s.fontSize = points;
        s.lineHeight = { unit: 'PIXELS', value: line };
        B.styles[[points, weight, line].join('/')] = s.id;
      }
    }

    if ((DATA.components || []).length) {
      const section = own(figma.createSection());
      section.name = 'Components';
      const sets = {}, loose = [];
      for (const o of DATA.components) {
        const c = B.component(o, section), cut = o.n.indexOf('/');
        if (cut > 0 && o.n.includes('=')) { c.name = o.n.slice(cut + 1); (sets[o.n.slice(0, cut)] = sets[o.n.slice(0, cut)] || []).push(c); } else loose.push(c);
      }
      await Promise.all(B.pending);
      for (const [name, variants] of Object.entries(sets)) {
        const s = figma.combineAsVariants(variants, section);
        s.name = name;
        s.layoutMode = 'HORIZONTAL';
        s.primaryAxisSizingMode = s.counterAxisSizingMode = 'AUTO';
        s.counterAxisAlignItems = 'CENTER';
        s.itemSpacing = 16;
        s.paddingLeft = s.paddingRight = s.paddingTop = s.paddingBottom = 16;
        loose.push(s);
      }
      let x = 60, y = 60, row = 0;
      for (const c of loose) {
        if (x > 60 && x + c.width > 1900) { x = 60; y += row + 24; row = 0; }
        c.x = x; c.y = y; x += c.width + 24; row = Math.max(row, c.height);
      }
      section.resizeWithoutConstraints(1960, y + row + 60);
      section.x = -2200;
      section.y = 0;
    }

    const frames = {};
    let x = 0, y = 0, row = 0;
    for (const s of DATA.scenes) {
      const f = own(figma.createFrame());
      page.appendChild(f);
      f.name = s.n;
      f.resize(s.size[0], s.size[1]);
      f.clipsContent = true;
      f.fills = [];
      for (const c of s.c) B.node(c, f);
      if (x && x + s.size[0] > 8000) { x = 0; y += row + 160; row = 0; }
      f.x = x; f.y = y; x += s.size[0] + 80; row = Math.max(row, s.size[1]);
      frames[s.n] = f;
    }
    await Promise.all(B.pending);

    const fade = { type: 'DISSOLVE', easing: { type: 'EASE_OUT' }, duration: .15 }, missing = [];
    let links = 0;
    for (const [n, d] of B.links) {
      const to = frames[d.go || d.open];
      if ((d.go || d.open) && !to) { missing.push(d.go || d.open); continue; }
      const action = d.back ? { type: 'BACK' } : d.close ? { type: 'CLOSE' }
        : { type: 'NODE', destinationId: to.id, navigation: d.go ? 'NAVIGATE' : 'OVERLAY', transition: d.go ? null : fade, resetScrollPosition: !d.go };
      await n.setReactionsAsync([...n.reactions, { trigger: { type: 'ON_CLICK' }, actions: [action] }]);
      links++;
    }
    if (missing.length) throw new Error('links to scenes that do not exist: ' + [...new Set(missing)].join(', '));

    const first = frames[DATA.scenes[0].n];
    page.flowStartingPoints = [{ nodeId: first.id, name: DATA.page }];
    for (const n of old) n.remove();
    figma.viewport.scrollAndZoomIntoView([first]);
    const rest = page.children.filter(n => !n.getPluginData('mockup')).length;
    return DATA.scenes.length + ' scenes, ' + (DATA.components || []).length + ' components, ' + links + ' links' + (rest ? ', ' + rest + ' other layers left as they were' : '') + (B.drift.length ? ', ' + B.drift.length + ' texts off by more than 3 pt' : '');
  } catch (e) {
    for (const n of [...page.children]) if (!before.includes(n)) n.remove();
    throw e;
  }
}
