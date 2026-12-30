import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import { resolve } from 'node:path';
import { readFileSync } from 'node:fs';

const pkg = JSON.parse(readFileSync(resolve(__dirname, 'package.json'), 'utf-8'));

export default defineConfig({
    // 渲染层单入口：启动骨架是主界面内的覆盖层（BootSkeleton.vue），不再有第二个闪屏页面
    build: {
        outDir: 'dist',
        rollupOptions: {
            input: {
                index: resolve(__dirname, 'index.html')
            }
        },
        target: 'safari16',
        cssTarget: 'safari16'
    },
    plugins: [vue()],
    define: {
        __APP_VERSION__: JSON.stringify(pkg.version)
    },
    resolve: {
        alias: {
            '@shared': resolve(__dirname, 'shared')
        }
    },
    server: {
        port: 5173,
        strictPort: true,
        // 显式绑 IPv4 回环：默认只监听 [::1]，WebView2 按 localhost 解析到 127.0.0.1，
        // 在本机会直接连接超时，dev 模式前端整片空白。
        host: '127.0.0.1',
        watch: {
            ignored: ['**/src-tauri/**']
        }
    }
});
