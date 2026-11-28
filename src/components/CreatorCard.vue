<script setup lang="ts">
// WUHUICL：单人署名（原版为 KAMUCL 官方测试与创作者名单）
const names = ['物晖'];
/** 版本号走编译期注入（与 App.vue 侧栏同源） */
const appVersion = __APP_VERSION__;
const CREATOR_SPACE = 'https://space.bilibili.com/526277131';
const ISSUES_URL = 'https://github.com/AUGUHDAR/WUHUICL';
/** 页脚恒为单行，不做任何 hover 展开/位移：
 *  旧实现 pointerenter 会撑高整块（.creator-reveal 0fr→1fr），进而成为 dashboard 行高来源、
 *  把「最近游戏」整块下拉。展开层已删除，高度恒定。 */
</script>
<template>
    <footer class="creator-card" data-ui="home:creators">
        <!-- 桌面端底部通栏署名条。「反馈与建议」/B站 都是真实入口，不是装饰文案。 -->
        <span class="creator-label" data-ui="CreatorCard:3b0bd35ff2cd">
            <span class="creator-tag">创作者<small lang="en">CREATOR</small></span>
            <span
                v-for="name in names"
                :key="name"
                data-ui="CreatorCard:7cd0fbc9196c"
                class="creator-name"
                >{{ name }}</span
            >
        </span>
        <span data-ui="CreatorCard:5031cfb3dd7e" class="creator-intro">
            如果你有任何的想反馈的 BUG 或者好的想法，欢迎去 B站、QQ、issues(
            GitHub
            )等地方联系物晖，也欢迎提交 PR！
        </span>
        <nav class="creator-links">
            <a
                data-ui="CreatorCard:86b4c178a448"
                class="creator-link creator-link--btn"
                :href="CREATOR_SPACE"
                target="_blank"
                rel="noopener noreferrer"
                @click.stop
                >B站</a
            >
            <a
                class="creator-link creator-link--btn"
                :href="ISSUES_URL"
                target="_blank"
                rel="noopener noreferrer"
                @click.stop
                >反馈与建议</a
            >
            <span class="creator-version">WUHUICL v{{ appVersion }}</span>
        </nav>
    </footer>
</template>
<style scoped>
/* 底部通栏署名条。
 *
 * 演进过的错误形态（都别再回去）：
 * ① 无底无框的裸文字 + 1px 极淡线 → 太细太虚，像页面漏了一行字；
 * ② 单行强制 nowrap + 截断 → 用户原文案（含 B站/QQ/GitHub/欢迎 PR）被吃掉，属于擅自删内容。
 *
 * 现在：实体卡片框（**border-strong 更厚一档**、surface-content 底、圆角），
 * 正文保留完整长句并允许换行（最多两行），右侧三个入口各自成胶囊按钮。
 * 由外层 grid 锁定第 2 行，压到页面底部，下方不再留空白。 */
.creator-card {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    grid-column: 1 / -1;
    grid-row: 2;
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    /* 用户两轮反馈「太细」→ 用 border-strong（比 border 深一档）并加粗到 1.5px */
    border: 1.5px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface-content);
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.creator-label {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
}
.creator-tag {
    display: flex;
    align-items: baseline;
    gap: 5px;
    color: var(--text);
    font-weight: 650;
}
.creator-tag small {
    font-size: var(--text-xs);
    letter-spacing: 0.6px;
    color: var(--text-dim);
    font-weight: 500;
}
/* 作者名：可点但不抢戏 */
.creator-name {
    padding: 1px 9px;
    border: 1px solid color-mix(in srgb, var(--border-strong) 80%, transparent);
    border-radius: 999px;
    background: var(--card-2);
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-xs);
    font-weight: 650;
}
/* 正文保留完整文案，允许两行（不截断、不删内容） */
.creator-intro {
    flex: 1;
    min-width: 0;
    line-height: 1.6;
}
.creator-link {
    color: var(--accent-2);
    text-decoration: none;
    transition: color var(--motion-fast) var(--ease-out);
}
.creator-link:hover {
    text-decoration: underline;
    text-underline-offset: 2px;
}
/* 右侧入口：各自成小胶囊，与正文分开（不再是一条线上的散字） */
.creator-links {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
}
.creator-link--btn {
    padding: 3px 10px;
    border: 1px solid color-mix(in srgb, var(--border-strong) 70%, transparent);
    border-radius: 999px;
    background: var(--card-2);
    color: var(--text);
    white-space: nowrap;
}
.creator-link--btn:hover {
    border-color: var(--accent);
    color: var(--accent-2);
    text-decoration: none;
}
.creator-version {
    flex: none;
    margin-left: var(--space-2);
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
}
/* 窄窗口：单行横排会把正文压到只剩一两个字、并让右侧胶囊挤出卡片 →
 * 改成「署名 + 说明」一行、「入口胶囊 + 版本号」下一行，两行各自完整可读。 */
@media (max-width: 1180px) {
    .creator-card {
        flex-wrap: wrap;
        row-gap: var(--space-2);
    }
    .creator-intro {
        flex: 1 1 240px;
    }
    .creator-links {
        margin-left: auto;
    }
}
@media (max-width: 620px) {
    .creator-card {
        align-items: flex-start;
    }
    /* DOM 顺序 = 阅读顺序：署名 → 说明 → 入口胶囊，各自占满一行 */
    .creator-intro {
        flex-basis: 100%;
    }
    .creator-links {
        flex: 1 1 100%;
        margin-left: 0;
        flex-wrap: wrap;
        row-gap: var(--space-2);
    }
    .creator-version {
        margin-left: 0;
    }
}
</style>
