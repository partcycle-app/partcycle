import prettier from 'eslint-config-prettier';
import path from 'node:path';
import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import { defineConfig, includeIgnoreFile } from 'eslint/config';
import globals from 'globals';
import ts from 'typescript-eslint';

const gitignorePath = path.resolve(import.meta.dirname, '.gitignore');

/**
 * The areas in src/lib and src/lib/components, from the bottom up. An area
 * may import from itself and those before it, so there are no circles between
 * them. `shared` stands for everything that belongs to no area.
 */
const areas = [
	['shared', 'api', 'auth', 'ui', 'loading', 'day', 'coming-soon', 'part-icon'],
	['service', 'status'],
	['parts'],
	['bikes'],
	['imports'],
	['rides'],
	['garage'],
	['account'],
	['settings'],
	['app']
];

/**
 * Keeps the files from importing what matches; relative paths would get around it.
 *
 * @param {string[]} files
 * @param {string} regex
 * @param {string} message
 * @returns {import('eslint').Linter.Config}
 */
const noImports = (files, regex, message) => ({
	files,
	rules: {
		'no-restricted-imports': [
			'error',
			{
				patterns: [
					{ regex, message },
					{ regex: '^\\.\\./', message: 'Write #lib/... for another folder.' }
				]
			}
		]
	}
});

const areaRules = areas.flatMap((folders, i) => {
	const above = areas.slice(i + 1).flat();
	const message = 'Areas may only import from those before them, see Structure in README.md.';
	return [
		noImports(
			folders.map((folder) => `src/lib/${folder}/**`),
			`^#lib/(${['components', ...above].join('|')})/`,
			message
		),
		// The top one, `app`, may import from all.
		...(above.length === 0
			? []
			: [
					noImports(
						folders.map((folder) => `src/lib/components/${folder}/**`),
						`^#lib/(components/)?(${above.join('|')})/`,
						message
					)
				])
	];
});

export default defineConfig(
	includeIgnoreFile(gitignorePath),
	// Generated from docs/openapi.json by `pnpm api:types`.
	{ ignores: ['src/lib/api/schema.d.ts'] },
	js.configs.recommended,
	ts.configs.strictTypeChecked,
	ts.configs.stylisticTypeChecked,
	svelte.configs.recommended,
	prettier,
	svelte.configs.prettier,
	{
		linterOptions: {
			reportUnusedDisableDirectives: 'error',
			reportUnusedInlineConfigs: 'error'
		},
		languageOptions: {
			parserOptions: { projectService: true },
			globals: globals.browser
		},
		rules: {
			// TypeScript checks undefined names itself, see
			// https://typescript-eslint.io/troubleshooting/faqs/eslint/#i-get-errors-from-the-no-undef-rule-about-global-variables-not-being-defined-even-though-there-are-no-typescript-errors
			'no-undef': 'off',

			// Restrictions in the spirit of the server's clippy setup.
			'no-console': 'error',
			'no-debugger': 'error',
			'no-alert': 'error',
			'no-eval': 'error',
			'no-implied-eval': 'error',
			'no-param-reassign': 'error',
			'no-var': 'error',
			'prefer-const': 'error',
			eqeqeq: ['error', 'always'],
			curly: ['error', 'all'],
			'object-shorthand': 'error',
			'@typescript-eslint/consistent-type-imports': 'error',
			'@typescript-eslint/consistent-type-exports': 'error',
			'@typescript-eslint/no-import-type-side-effects': 'error',
			'@typescript-eslint/switch-exhaustiveness-check': [
				'error',
				{ considerDefaultExhaustiveForUnions: false, requireDefaultForNonUnion: true }
			],
			'@typescript-eslint/prefer-readonly': 'error',
			'@typescript-eslint/no-shadow': 'error',
			'@typescript-eslint/default-param-last': 'error',
			'@typescript-eslint/no-unused-vars': [
				'error',
				{ argsIgnorePattern: '^_', varsIgnorePattern: '^_', caughtErrors: 'all' }
			],
			'@typescript-eslint/ban-ts-comment': [
				'error',
				{ 'ts-expect-error': 'allow-with-description', minimumDescriptionLength: 10 }
			],

			// Svelte beyond the recommended set.
			'svelte/block-lang': ['error', { script: 'ts', style: null }],
			'svelte/button-has-type': 'error',
			'svelte/no-target-blank': 'error',
			'svelte/no-inline-styles': 'error',
			'svelte/no-useless-mustaches': 'error',
			'svelte/valid-compile': 'error'
		}
	},
	{
		files: ['**/*.svelte', '**/*.svelte.ts', '**/*.svelte.js'],
		languageOptions: {
			parserOptions: {
				projectService: true,
				extraFileExtensions: ['.svelte'],
				parser: ts.parser
			}
		},
		rules: {
			// `let { ... } = $props()` is the Svelte idiom; this variant knows runes.
			'prefer-const': 'off',
			'svelte/prefer-const': 'error'
		}
	},
	...areaRules,
	{
		// Button, ListRow and MenuItem render a link from `href`; callers build it with resolve().
		files: [
			'src/lib/components/ui/button/button.svelte',
			'src/lib/components/ui/list-row.svelte',
			'src/lib/components/app/menu-item.svelte'
		],
		rules: { 'svelte/no-navigation-without-resolve': 'off' }
	},
	{
		// Build and tool configuration and the end-to-end tests run in Node.
		files: ['*.config.js', '*.config.ts', 'scripts/**', 'e2e/**'],
		languageOptions: { globals: globals.node }
	}
);
