import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '#lib/api/client.js';
import { empty } from '#lib/api/empty.js';
import type { components } from '#lib/api/schema.js';
import { forgetLists } from '#lib/shared/data.js';
import type { PaneForm } from './part-action.js';
import { loadPartForm } from './part-forms.js';
import { loadPartLists, loadPartPage, loadPartView, sharedPartLists } from './part-page.js';

type Schemas = components['schemas'];

const now = new Date('2026-12-19T12:00:00Z');
const day = '2026-01-01T00:00:00Z';
const usage = { distance: 0, moving_time: 0 };
const counted = { usage, initial_distance: 0, initial_moving_time: 0, created_at: day };

const bike: Schemas['Bike'] = {
	...empty.bike,
	...counted,
	id: 'grinder',
	name: 'Grinder',
	bike_type: 'gravel',
	is_default: true
};

function part(
	id: string,
	type: Schemas['ComponentType'],
	on: string | null,
	more: Partial<Schemas['Component']> = {}
): Schemas['Component'] {
	const mount =
		on === null
			? null
			: { id: `m-${id}`, parent_id: on, slot: type, mounted_at: day, on_bike_since: null };
	return { ...empty.component, ...counted, id, type, name: id, serviceable: true, mount, ...more };
}

const parts = [
	part('wheel', 'rear_wheel', 'grinder'),
	part('tire', 'tire', 'wheel'),
	part('chain', 'chain', 'grinder'),
	part('spare', 'chain', null),
	part('fork', 'fork', 'grinder', { serviceable: false }),
	part('worn', 'chain', null, { retired_at: day })
];
const rule = (id: string, component_id: string, kind: Schemas['ServiceKind']) => ({
	...empty.rule,
	id,
	component_id,
	kind,
	status: { ...empty.status, due: true, remaining_distance: -1, progress: 1 }
});
const list = (...items: unknown[]) => ({ items, next_cursor: null });

/** What the API has, by path; a number is the status of an error. */
let served: Record<string, unknown>;
const asked = (path: string): number =>
	get.mock.calls.filter((call: unknown[]) => call[0] === path).length;

const get = vi.spyOn(api, 'GET');

beforeEach(() => {
	forgetLists();
	served = {
		'/v1/bikes': list(bike),
		'/v1/components': list(...parts),
		'/v1/service-rules': list(
			rule('r1', 'chain', 'wax'),
			rule('r2', 'worn', 'wax'),
			rule('r3', 'grinder', 'clean')
		),
		'/v1/component-types': list(
			{
				...empty.componentType,
				key: 'chain',
				service_kinds: ['wax', 'lube'],
				measure_alone: true,
				subtype_overrides: []
			},
			{
				...empty.componentType,
				key: 'bike',
				service_kinds: ['clean'],
				measure_alone: false,
				subtype_overrides: []
			}
		)
	};
	get.mockImplementation(((path: string, options?: { params?: { path?: { id?: string } } }) => {
		const one = parts.find((p) => p.id === options?.params?.path?.id);
		const answer =
			served[path] ??
			(path === '/v1/components/{id}' ? (one === undefined ? 404 : { ...one, wear: [] }) : list());
		return Promise.resolve(
			typeof answer === 'number'
				? { response: new Response(null, { status: answer }) }
				: { data: answer, response: new Response() }
		);
	}) as never);
});
afterEach(() => {
	get.mockReset();
});

describe('sharedPartLists', () => {
	it('loads the lists once for all parts of a page, and again with new page data', async () => {
		const lists = sharedPartLists();
		const page = {};
		expect(lists(page)).toBe(lists(page));
		await lists(page);
		expect(asked('/v1/service-rules')).toBe(1);
		forgetLists();
		await lists({});
		expect(asked('/v1/service-rules')).toBe(2);
	});

	it('asks again after a failure, also for the same page data', async () => {
		const lists = sharedPartLists();
		const page = {};
		const rules = served['/v1/service-rules'];
		served['/v1/service-rules'] = 503;
		await expect(lists(page)).rejects.toMatchObject({ status: 503 });
		served['/v1/service-rules'] = rules;
		expect((await lists(page)).rules).toHaveLength(3);
	});
});

describe('loadPartView', () => {
	const view = (id: string) => loadPartView(fetch, id, 'metric', loadPartLists(fetch), now);

	it('finds the bike through the wheel', async () => {
		const tire = await view('tire');
		expect(tire.bike).toEqual({ id: 'grinder', name: 'Grinder', type: 'gravel' });
		expect((await view('wheel')).children.map((row) => row.id)).toEqual(['tire']);
		expect((await view('spare')).bike).toBeNull();
	});

	it('has the rules of the part itself, none once it is retired', async () => {
		expect((await view('chain')).rules.map((r) => r.id)).toEqual(['r1']);
		expect((await view('worn')).rules).toEqual([]);
	});

	it('says whether the part is missing or the server has a problem', async () => {
		await expect(view('gone')).rejects.toMatchObject({ name: 'Error', status: 404 });
		served['/v1/components/{id}'] = 503;
		await expect(view('chain')).rejects.toMatchObject({ status: 503 });
	});

	it('does not open the part page without its history', async () => {
		served['/v1/components/{id}/usage-history'] = 503;
		await expect(
			loadPartPage(fetch, 'chain', Promise.resolve('metric'), now)
		).rejects.toMatchObject({ status: 503 });
	});
});

describe('loadPartForm', () => {
	const form = (id: string, action: PaneForm['action'], more: Partial<PaneForm> = {}) =>
		loadPartForm(fetch, { id, action, kind: null, ...more }, () => 'metric');

	it('opens the service form of a part with its stock', async () => {
		expect(await form('chain', 'service')).toMatchObject({
			subject: { id: 'chain', isBike: false },
			bike: { id: 'grinder' },
			rules: [{ id: 'r1' }],
			stock: [{ id: 'spare' }]
		});
	});

	it('opens it for the bike itself, also from a link that does not say so', async () => {
		const wanted = {
			subject: { id: 'grinder', isBike: true },
			rules: [{ id: 'r3' }],
			componentType: { service_kinds: ['clean'] }
		};
		expect(await form('grinder', 'service', { isBike: true })).toMatchObject(wanted);
		expect(asked('/v1/components/{id}')).toBe(0);
		expect(await form('grinder', 'service')).toMatchObject(wanted);
	});

	it('does not take a server error for a missing part', async () => {
		served['/v1/components/{id}'] = 503;
		await expect(form('grinder', 'service')).rejects.toMatchObject({ status: 503 });
	});

	it.each([
		['a part that is gone', 'gone', 'service', {}],
		['a part with nothing to service', 'fork', 'service', {}],
		['a part with a reminder for all it can have', 'chain', 'remind', {}],
		['a bike that is gone', 'gone', 'service', { isBike: true }],
		['a form that bikes do not have', 'grinder', 'swap', { isBike: true }]
	] as const)('is not found for %s', async (_, id, action, more) => {
		await expect(form(id, action, more)).rejects.toMatchObject({ status: 404 });
	});

	it('takes along what is on a part that comes off', async () => {
		const data = await form('wheel', 'unmount');
		expect('children' in data && data.children.map((row) => row.id)).toEqual(['tire']);
	});
});
