const fs = require('fs'), path = require('path');
const pack = (data, out) => {
  for (const key of ['page', 'scenes']) if (!data[key] || !data[key].length) throw new Error('mockup.json needs "' + key + '"');
  const here = f => fs.readFileSync(path.join(__dirname, f), 'utf8');
  fs.mkdirSync(out, { recursive: true });
  fs.writeFileSync(path.join(out, 'code.js'), 'const DATA = ' + JSON.stringify(data) + ';\n' + here('builder.js') + here('mount.js')
    + "mount(DATA).then(done => figma.closePlugin(done), e => { console.error(e); figma.closePlugin('Error: ' + e.message); });\n");
  fs.writeFileSync(path.join(out, 'manifest.json'), JSON.stringify({ name: 'Mockup · ' + data.page, id: 'mockup-' + data.page.toLowerCase().replace(/[^a-z0-9]+/g, '-'), api: '1.0.0', main: 'code.js', editorType: ['figma'], documentAccess: 'dynamic-page', networkAccess: { allowedDomains: ['none'] } }, null, 2) + '\n');
  return path.join(out, 'code.js');
};
if (require.main === module) {
  const [input, out = 'plugin'] = process.argv.slice(2);
  if (!input) { console.error('usage: node pack.js mockup.json [folder]'); process.exit(2); }
  const made = pack(JSON.parse(fs.readFileSync(input, 'utf8')), out);
  console.log(made, Math.ceil(fs.statSync(made).size / 1024) + ' KB');
}
module.exports = pack;
