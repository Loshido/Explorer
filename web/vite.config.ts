import { defineConfig } from 'vite';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
	plugins: [tailwindcss()],
	build: {
		target: 'esnext',
		outDir: '../../dist',
		emptyOutDir: true,
		rollupOptions: {
			input: {
				folder: '/folder/index.html',
				login: '/login/index.html',
				404: '/404/index.html'
			}
		}
	},
	root: './src',
	appType: 'mpa'
});
