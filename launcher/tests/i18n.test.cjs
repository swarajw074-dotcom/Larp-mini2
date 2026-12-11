const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { createRequire } = require('node:module')
const test = require('node:test')
const vm = require('node:vm')
const ts = require('typescript')

const sourceDir = path.resolve(__dirname, '..', 'src')

// Exercise the production translator without starting Tauri or requiring a DOM.
// Each harness owns its module cache so language changes cannot leak between tests.
function createHarness() {
  const cache = new Map()
  const document = { documentElement: { lang: 'en' } }

  function load(filename) {
    filename = path.resolve(filename)
    if (cache.has(filename)) return cache.get(filename).exports
    const module = { exports: {} }
    cache.set(filename, module)
    const compiled = ts.transpileModule(fs.readFileSync(filename, 'utf8'), {
      fileName: filename,
      compilerOptions: {
        module: ts.ModuleKind.CommonJS,
        target: ts.ScriptTarget.ES2022,
      },
    }).outputText
    const requireFromFile = createRequire(filename)
    const localRequire = specifier => {
      if (!specifier.startsWith('.')) return requireFromFile(specifier)
      const dependency = path.resolve(path.dirname(filename), specifier)
      return load(path.extname(dependency) ? dependency : `${dependency}.ts`)
    }
    vm.runInNewContext(compiled, {
      module,
      exports: module.exports,
      require: localRequire,
      document,
    }, { filename })
    return module.exports
  }

  return { i18n: load(path.join(sourceDir, 'i18n.ts')), document, load }
}

test('English is the default and unsupported language values restore it', () => {
  const { i18n, document } = createHarness()
  assert.equal(i18n.getLanguage(), 'en')
  assert.equal(i18n.t('Play'), 'Play')
  assert.equal(i18n.t('Downloading VODKA v0.5.5…'), 'Downloading VODKA v0.5.5…')

  for (const value of [undefined, null, '', 'unsupported', 'zh-cn', 123]) {
    i18n.setLanguage('zh-CN')
    assert.equal(i18n.setLanguage(value), 'en')
    assert.equal(i18n.getLanguage(), 'en')
    assert.equal(document.documentElement.lang, 'en')
    assert.equal(i18n.t('Play'), 'Play')
  }
})

test('switching languages updates document metadata without leaking Chinese fallback', () => {
  const { i18n, document } = createHarness()
  assert.equal(i18n.setLanguage('zh-CN'), 'zh-CN')
  assert.equal(document.documentElement.lang, 'zh-CN')
  assert.equal(i18n.t('Play'), '启动游戏')

  i18n.setLanguage('fr')
  assert.equal(document.documentElement.lang, 'fr')
  assert.equal(i18n.t('Play'), 'Jouer')
  // French has no backend template for this message: keep the English source.
  assert.equal(i18n.t('Unknown setting future_option'), 'Unknown setting future_option')
  assert.equal(i18n.t('Untranslated future setting'), 'Untranslated future setting')

  i18n.setLanguage('zh-CN')
  assert.equal(i18n.t('Unknown setting future_option'), '未知设置 future_option')
  i18n.setLanguage('en')
  assert.equal(i18n.t('Play'), 'Play')
  assert.equal(i18n.t('Unknown setting future_option'), 'Unknown setting future_option')
})

test('Chinese covers controls, setup and backend-provided setting descriptions', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  assert.equal(i18n.t('Game & Paths'), '游戏与路径')
  assert.equal(i18n.t('Vehicle Camera Auto-Center'), '载具视角自动回正')
  assert.equal(i18n.t('Mouse left'), '鼠标左键')
  assert.equal(i18n.t('Windows pagefile'), 'Windows 分页文件')
  assert.equal(i18n.t('Choose a supported launcher language'), '请选择支持的启动器语言')
  assert.equal(i18n.t('Texture detail'), '纹理细节')
  assert.equal(
    i18n.t('Experimental. Off: skips heat shimmer distortion while keeping sky and atmosphere intact.'),
    '实验性功能。关闭后移除热空气造成的画面扭曲，保留天空和大气效果。',
  )
  assert.equal(
    i18n.t('Aims from cars and boats without braking or opening the Weapon Wheel (RMB by default).'),
    '在汽车或船只中瞄准，不会刹车或打开武器轮盘（默认鼠标右键）。',
  )
})

test('backend templates preserve paths, versions, checksums and numeric arguments', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  const filename = String.raw`R:\Games\玩家 [test]\$& {9}\vodka.exe`
  assert.equal(i18n.t(`Reading ${filename}`), `读取 ${filename}`)
  assert.equal(i18n.t(`Select the folder containing ${filename}`), `请选择包含 ${filename} 的文件夹`)
  // Valid relative filenames can also be ordinary translated interface words.
  for (const filename of ['Ready', 'High', 'Default', '{0}']) {
    assert.equal(i18n.t(`Opening ${filename}`), `打开 ${filename}`)
    assert.equal(i18n.t(`Reading ${filename}`), `读取 ${filename}`)
  }
  assert.equal(i18n.t('Downloading VODKA v0.5.5-rc.2…'), '正在下载 VODKA v0.5.5-rc.2…')
  assert.equal(i18n.t('Version 572.09.'), '版本 572.09。')
  assert.equal(
    i18n.t('SHA-256 mismatch for vodka-win64.zip. Expected 0123abcdef, received fedcba3210'),
    'vodka-win64.zip 的 SHA-256 不匹配。预期为 0123abcdef，实际为 fedcba3210',
  )
})

test('specific backend templates take precedence over broad file-operation templates', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  // These also match "Reading {0}", "Installing {0}" and "Downloading {0}".
  assert.equal(i18n.t('Reading the GitHub release response'), '读取 GitHub 的发布响应')
  assert.equal(i18n.t('Reading process output: Operation canceled'), '读取进程输出：操作已取消')
  assert.equal(i18n.t('Installing updated vodka-launcher.exe'), '安装更新后的 vodka-launcher.exe')
  assert.equal(i18n.t('Downloading VODKA v0.5.5…'), '正在下载 VODKA v0.5.5…')
})

test('nested backend messages translate their labels and optional save-backup notes', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  assert.equal(i18n.t('Invalid value for Texture detail'), '纹理细节 的值无效')
  assert.equal(i18n.t('Stream budget must be a positive number of MB'), '流式加载预算必须为正数，单位为 MB')
  assert.equal(i18n.t('Prepare Shaders ended with exit code 101 (0x00000065)'), '准备着色器已结束，退出码为 101（0x00000065）')
  assert.equal(i18n.t('Imported 0 save files.'), '已导入 0 个存档文件。')
  const backup = String.raw`R:\Saves\backup-1`
  assert.equal(
    i18n.t(`Imported 2 save files. Your previous VODKA saves were kept in ${backup}.`),
    `已导入 2 个存档文件。之前的 VODKA 存档已保留在 ${backup}。`,
  )
})

test('frontend interpolation preserves literal arguments, zero and unresolved placeholders', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  const literal = '$& {1} <DLSS>'
  assert.equal(i18n.t('Default ({0} · {1})', literal, 0), `默认（${literal} · 0）`)
  assert.equal(i18n.t('Unknown {0} / {0} / {1} / {2}', literal, 0), `Unknown ${literal} / ${literal} / 0 / {2}`)
  assert.equal(i18n.t('Default ({0} · {1})'), '默认（{0} · {1}）')
})

test('unknown raw logs and paths are unchanged, including strings that only contain a known message', () => {
  const { i18n } = createHarness()
  i18n.setLanguage('zh-CN')
  const untouched = [
    'PROGRESS 4/12 compiling',
    'programs     59 translated of 60 (600 IR instructions)',
    'larp: unhandled exception 0xe06d7363 at KERNELBASE.dll+0xc569a',
    '[stdout] Downloading VODKA v0.5.5…',
    'trace: Operation canceled (raw game output)',
    String.raw`R:\Games\Reading source\vodka.exe`,
    String.raw`\\server\share\玩家\shader-replace`,
    '/games/Reading source/vodka.exe',
    'future_setting=value {0}',
    '',
  ]
  for (const source of untouched) assert.equal(i18n.t(source), source)
})

test('backend template translations retain every parameter and have unambiguous source keys', () => {
  const { load } = createHarness()
  const { zhBackendTemplates } = load(path.join(sourceDir, 'locales', 'zh-backend.ts'))
  const sources = new Set()
  const parameters = text => [...new Set([...text.matchAll(/\{(\d+)\}/g)].map(match => Number(match[1])))].sort((a, b) => a - b)
  assert.ok(zhBackendTemplates.length > 0)
  for (const { source, target, translateParameters = [] } of zhBackendTemplates) {
    assert.equal(sources.has(source), false, `Duplicate template: ${source}`)
    sources.add(source)
    assert.ok(source.replace(/\{\d+\}/g, '').trim(), `Catch-all template: ${source}`)
    assert.deepEqual(parameters(target), parameters(source), `Changed parameters: ${source}`)
    for (const index of translateParameters) {
      assert.ok(parameters(source).includes(index), `Unknown nested parameter ${index}: ${source}`)
    }
  }
})
