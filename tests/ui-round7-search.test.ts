import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(root, rel), 'utf8');

test('社区检索增强：输入联想、中文即搜与词典提示已接入新社区页', () => {
  const page = read('src/pages/CommunityPage.vue');
  const api = read('src/api.ts');
  assert.match(api, /export const communitySuggest = \(keyword: string, kind: CommunityKind\)/);
  assert.match(api, /export const communityMcmod = \(keyword: string\)/);
  assert.match(page, /communitySuggest/);
  assert.match(page, /communityMcmod/);
  assert.match(page, /cm-suggest-list/);
  assert.match(page, /onKeywordInput/);
  assert.match(page, /onKeywordKeydown/);
  assert.match(page, /onCompositionStart/);
  assert.match(page, /liveTimer = setTimeout\(\(\) => \{/);
  assert.doesNotMatch(page, /if \(!loading\.value\) resetAndSearch\(\)/);
  assert.match(page, /warnings\.value = append \? \[\.\.\.new Set\(\[\.\.\.warnings\.value, \.\.\.nextWarnings\]\)\] : nextWarnings/);
  assert.match(page, /class="cm-search-hints"/);
  assert.match(page, /检索增强/);
  assert.match(page, /placeholder="输入中文名、别名或英文名（支持模糊联想）…"/);
});

test('社区页恢复 27 分类筛选，且整合包页自动让位给全量筛选', () => {
  const page = read('src/pages/CommunityPage.vue');
  const css = read('src/ui-modern.css');
  assert.match(page, /const CATEGORY_OPTIONS = \[/);
  assert.match(page, /value: '412\/technology', label: '科技'/);
  assert.match(page, /value: '421\/library', label: '支持库'/);
  assert.match(page, /v-if="kind === 'mod'" class="cm-field cm-field-cat"/);
  assert.match(page, /category: kind\.value === 'mod' && category\.value \? category\.value : undefined/);
  assert.match(page, /if \(k === 'modpack'\) \{[\s\S]*?if \(!versionTouched\.value\) mcVersion\.value = '';[\s\S]*?if \(!loaderTouched\.value\) loader\.value = '';/);
  assert.match(page, /relaxFiltersAndSearch/);
  assert.match(css, /\.cm-field-cat \{ flex: 0 1 132px; min-width: 116px; \}/);
  assert.match(css, /\.cm-suggest \{/);
  assert.match(css, /\.cm-suggest-enter-from, \.cm-suggest-leave-to \{ opacity: 0; transform: translateY\(-5px\) scale\(\.985\); \}/);
  assert.match(css, /\.cm-search-hints \{/);
});

test('后端按分类查百科词典，并恢复 community:suggest / community:mcmod IPC', () => {
  const wiki = read('src-tauri/src/community_wiki.rs');
  const rs = read('src-tauri/src/community.rs');
  assert.match(wiki, /pub fn search_wiki_kind\(query: &str, kind: &str, max: usize\)/);
  assert.match(wiki, /pub kind: &'static str/);
  assert.match(wiki, /modpack_dictionary_is_selectable_by_kind/);
  assert.match(rs, /"community:suggest" => Some\(Ok\(community_suggest\(/);
  assert.match(rs, /"community:mcmod" => Some\(mcmod_lookup\(/);
  assert.match(rs, /let chinese = \(q\.kind == "mod" \|\| q\.kind == "modpack"\) && has_cjk\(&q\.keyword\);/);
  assert.match(rs, /search_wiki_kind\(&q\.keyword, &q\.kind, 5\)/);
  assert.match(rs, /fn attach_wiki_identity\(r: Value, kind: &str\)/);
  assert.match(rs, /fn with_zh_title\(list: Vec<Value>, kind: &str\)/);
  assert.match(rs, /suggest_modpack_chinese_maps_to_english_identity/);
});
