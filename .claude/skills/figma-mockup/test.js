const fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert'), pack = require('./pack.js');

const fake = () => {
  let count = 0, saved = 0;
  const all = new Map();
  class Node {
    constructor(type) { this.type = type; this.id = 'n' + ++count; this.name = type; this.children = []; this.parent = null; this.reactions = []; this.x = this.y = 0; this.width = this.height = 100; this.data = {}; all.set(this.id, this); }
    appendChild(c) { assert(c !== this); if (c.parent) c.parent.children.splice(c.parent.children.indexOf(c), 1); c.parent = this; this.children.push(c); }
    remove() { if (this.parent) this.parent.children.splice(this.parent.children.indexOf(this), 1); this.parent = null; all.delete(this.id); }
    resize(w, h) { assert(w >= .01 && h >= .01, this.name + ' ' + w + '×' + h); this.width = w; this.height = h; }
    resizeWithoutConstraints(w, h) { this.resize(w, h); }
    rescale(k) { this.width *= k; this.height *= k; }
    setPluginData(k, v) { this.data[k] = v; }
    getPluginData(k) { return this.data[k] || ''; }
    findAll(f) { return this.children.flatMap(c => [...(f(c) ? [c] : []), ...c.findAll(f)]); }
    createInstance() { const copy = n => { const c = make(n.type === 'COMPONENT' ? 'INSTANCE' : n.type); c.name = n.name; for (const k of n.children) c.appendChild(copy(k)); return c; }; return copy(this); }
    async setReactionsAsync(list) { for (const r of list) for (const a of r.actions) { assert(['NODE', 'BACK', 'CLOSE'].includes(a.type)); if (a.type === 'NODE') assert(all.has(a.destinationId) && a.navigation); } this.reactions = list; }
    async setTextStyleIdAsync() {}
    setRangeFontName() {} setRangeFontSize() {} setRangeFills() {} setRangeLetterSpacing() {} setRangeTextDecoration() {}
  }
  const root = new Node('DOCUMENT');
  const make = type => new Node(type);
  const variables = {};
  const figma = {
    root, currentPage: null, viewport: { scrollAndZoomIntoView() {} },
    loadAllPagesAsync: async () => {}, loadFontAsync: async () => {}, saveVersionHistoryAsync: async () => { saved++; },
    setCurrentPageAsync: async p => { figma.currentPage = p; },
    createPage: () => { const p = make('PAGE'); root.appendChild(p); return p; },
    createFrame: () => make('FRAME'), createText: () => make('TEXT'), createRectangle: () => make('RECTANGLE'), createComponent: () => make('COMPONENT'), createSection: () => { const s = make('SECTION'); figma.currentPage.appendChild(s); return s; },
    createNodeFromSvg: svg => { assert(svg.startsWith('<svg')); const f = make('FRAME'); f.appendChild(make('VECTOR')); return f; },
    combineAsVariants: (list, parent) => { assert(list.length > 1 && list.every(c => c.name.includes('='))); const s = make('COMPONENT_SET'); parent.appendChild(s); list.forEach(c => s.appendChild(c)); return s; },
    base64Decode: s => Buffer.from(s, 'base64'), createImage: bytes => ({ hash: 'h' + bytes.length }),
    getLocalTextStylesAsync: async () => [], createTextStyle: () => ({ id: 's' + ++count, set fontName(font) { assert(font.style, 'a text style without a font style'); } }),
    variables: {
      getLocalVariableCollectionsAsync: async () => Object.values(variables),
      createVariableCollection: name => (variables[name] = { name, variableIds: [], modes: [{ modeId: 'm' }] }),
      createVariable: (name, set) => { const v = { id: 'v' + ++count, name, setValueForMode() {} }; set.variableIds.push(v.id); all.set(v.id, v); return v; },
      getVariableByIdAsync: async id => all.get(id),
      setBoundVariableForPaint: paint => ({ ...paint, bound: true }),
    },
    closePlugin: text => { figma.done(text); },
  };
  return { figma, root, all, saves: () => saved };
};

const run = (data, world) => new Promise(done => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'mockup-'));
  const code = fs.readFileSync(pack(data, dir), 'utf8');
  world.figma.done = done;
  new Function('figma', 'console', code)(world.figma, { error() {} });
});

const text = (n, x, y, go) => ({ k: 'T', n, b: [x, y, 60, 16], lh: 16, al: 'L', s: [[n, 13, 400, 'ff1d1d1f', 0, 0, 0]], ...go });
const toggle = (id, state, fill) => ({ id, n: 'Switch/State=' + state, w: { k: 'F', n: 'Switch', b: [0, 0, 26, 15], f: fill, r: 7.5, c: [{ k: 'F', n: 'Knob', b: [state === 'On' ? 12 : 1, 1, 13, 13], f: 'ffffffff', r: 6.5, sh: [[0, 1, 2, 0, '33000000']] }] } });
const example = {
  page: 'Example',
  colors: [['ff0270f5', 'accent', ['ALL_FILLS']]],
  texts: [['Body', 13, 400, 16], ['Clock', 80, 300, 92]],
  svgs: { chevron: '<svg width="8" height="12" viewBox="0 0 8 12" xmlns="http://www.w3.org/2000/svg"><path d="m1 1 5 5-5 5" fill="none" stroke="#000"/></svg>' },
  images: { dot: 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==' },
  components: [toggle('on', 'On', 'ff0270f5'), toggle('off', 'Off', '1e000000'), { id: 'chevron', n: 'Chevron', w: { k: 'V', n: 'Chevron', b: [0, 0, 8, 12], v: 'chevron' } }],
  scenes: [
    { n: 'General', size: [400, 300], c: [
      { k: 'F', n: 'Row', b: [20, 20, 360, 44], f: 'ffffffff', r: 10, go: 'About', c: [text('About', 12, 14), { k: 'C', n: 'Chevron', id: 'chevron', b: [340, 16, 8, 12] }] },
      { k: 'F', n: 'Row', b: [20, 72, 360, 44], f: 'ffffffff', r: [10, 10, 0, 0], bd: [['1e000000', 1, 'I']], c: [text('Wi-Fi', 12, 14), { k: 'C', n: 'Switch', id: 'on', b: [322, 14, 26, 15] }] },
      { k: 'F', n: 'More', b: [20, 124, 60, 24], f: 'ff0270f5', r: 12, open: 'Menu', c: [text('More', 12, 4)] },
      { k: 'I', n: 'Photo', b: [300, 200, 40, 40], i: 'dot' },
    ] },
    { n: 'About', size: [400, 300], c: [text('Back', 20, 20, { back: 1 }), { k: 'C', n: 'Switch', id: 'off', b: [322, 14, 26, 15] }] },
    { n: 'Menu', size: [160, 60], c: [{ k: 'F', n: 'Menu', b: [0, 0, 160, 60], gl: 1, r: 12, close: 1, c: [text('Rename…', 12, 8)] }] },
  ],
};

(async () => {
  if (process.argv[2]) {
    const world = fake();
    const done = await run(JSON.parse(fs.readFileSync(process.argv[2], 'utf8')), world);
    console.log(done, '|', world.all.size, 'nodes');
    return process.exit(/^Error/.test(done) ? 1 : 0);
  }
  const world = fake(), page = world.figma.createPage();
  page.name = 'Example';
  const note = world.figma.createFrame();
  note.name = 'A note from a person';
  page.appendChild(note);

  const first = await run(example, world);
  assert.strictEqual(first, '3 scenes, 3 components, 4 links, 1 other layers left as they were');
  const frames = page.children.filter(n => n.type === 'FRAME' && n !== note);
  assert.deepStrictEqual(frames.map(f => f.name), ['General', 'About', 'Menu']);
  const section = page.children.find(n => n.type === 'SECTION');
  assert.deepStrictEqual(section.children.map(c => c.type + ' ' + c.name).sort(), ['COMPONENT Chevron', 'COMPONENT_SET Switch']);
  assert.deepStrictEqual(section.children.find(c => c.type === 'COMPONENT_SET').children.map(c => c.name), ['State=On', 'State=Off']);
  assert.strictEqual(page.findAll(n => n.type === 'INSTANCE' && n.parent.type !== 'INSTANCE').length, 3);
  const actions = page.findAll(n => n.reactions.length).map(n => n.reactions[0].actions[0]);
  assert.deepStrictEqual(actions.map(a => a.navigation || a.type), ['NAVIGATE', 'OVERLAY', 'BACK', 'CLOSE']);
  assert.strictEqual(actions[0].destinationId, frames[1].id);
  assert.strictEqual(page.flowStartingPoints[0].nodeId, frames[0].id);

  await run(example, world);
  assert.strictEqual(world.saves(), 2);
  assert.strictEqual(page.children.filter(n => n.type === 'FRAME').length, 4);
  assert.strictEqual(page.children.filter(n => n.type === 'SECTION').length, 1);
  assert(page.children.includes(note) && !frames.some(f => page.children.includes(f)));

  const kept = [...page.children];
  for (const broken of [
    { ...example, scenes: [...example.scenes, { n: 'Broken', size: [10, 10], c: [{ k: 'C', n: 'Gone', id: 'gone', b: [0, 0, 1, 1] }] }] },
    { ...example, scenes: [{ n: 'General', size: [10, 10], c: [text('Lost', 0, 0, { go: 'Nowhere' })] }] },
  ]) {
    assert(/^Error: (missing component gone|links to scenes that do not exist: Nowhere)$/.test(await run(broken, world)));
    assert.deepStrictEqual(page.children, kept);
  }
  console.log('ok:', first);
})().catch(e => { console.error(e); process.exit(1); });
