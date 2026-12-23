import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildSubtree } from '#lib/bike.js';
import { drawnAs, type WheelSide } from '#lib/drawn.js';
import { stockFor } from '#lib/service.js';
import type { components } from '#lib/api/schema.js';
import type { PageLoad } from './$types';

type ComponentType = components['schemas']['ComponentType'];

export const load: PageLoad = async ({ fetch, params, parent, url }) => {
	const path = { id: params.id };
	const [component, rules, bikes, parts, types] = await Promise.all([
		api.GET('/v1/components/{id}', { fetch, params: { path } }),
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { limit: 200, cursor } } })
		),
		// Which service kinds fit which part, and what is measured on it.
		allPages(() => api.GET('/v1/component-types', { fetch }))
	]);
	const typeOf = (key: ComponentType, subtype: string | null = null) => {
		const type = types.find((t) => t.key === key);
		// A subtype may differ from its type (a rigid fork: replace only).
		const override = type?.subtype_overrides.find((o) => o.subtype === subtype);
		return {
			service_kinds: override?.service_kinds ?? type?.service_kinds ?? [],
			measurement: type?.measurement ?? null,
			measure_alone: type?.measure_alone ?? false
		};
	};

	const { user } = await parent();
	const own = rules.filter((r) => r.component_id === params.id);
	const kind = url.searchParams.get('kind');

	if (component.data === undefined) {
		// Rules on the bike itself (brake bleed) log their service here too.
		const bike = bikes.find((b) => b.id === params.id);
		if (bike !== undefined && params.action === 'service') {
			return {
				action: params.action,
				subject: {
					id: bike.id,
					name: bike.name,
					type: 'bike' as const,
					isBike: true,
					usage: bike.usage,
					wear: [],
					mount: null
				},
				bike: { id: bike.id, name: bike.name, type: bike.bike_type ?? 'gravel' },
				drawn: [],
				componentType: typeOf('bike'),
				rules: own,
				stock: [],
				children: [],
				kind
			};
		}
		const problem = problemOf(component);
		error(problem.status === 404 ? 404 : 500, problem.detail ?? problem.title);
	}

	const part = component.data;
	if (params.action === 'service' && !part.serviceable) {
		// Nothing to service (a rigid fork); swapping and unmounting still work.
		error(404, 'This part has nothing to service');
	}
	const bikeById = new Map(bikes.map((b) => [b.id, b]));
	const partById = new Map(parts.map((p) => [p.id, p]));

	// Walk up the mount tree to the bike (a tire hangs on a wheel on a bike).
	let bike = null;
	let side: WheelSide | null = null;
	let current = part.mount?.parent_id;
	for (let depth = 0; depth < 16 && current !== undefined; depth += 1) {
		bike = bikeById.get(current) ?? null;
		if (bike !== null) {
			break;
		}
		const mount = partById.get(current)?.mount;
		if (mount?.slot === 'front_wheel' || mount?.slot === 'rear_wheel') {
			side = mount.slot === 'front_wheel' ? 'front' : 'rear';
		}
		current = mount?.parent_id;
	}
	const place = drawnAs(part.type, part.mount?.slot ?? null, side);

	return {
		action: params.action,
		subject: {
			id: part.id,
			name: part.name,
			type: part.type,
			isBike: false,
			usage: part.usage,
			wear: part.wear,
			mount: part.mount ?? null
		},
		bike: bike === null ? null : { id: bike.id, name: bike.name, type: bike.bike_type ?? 'gravel' },
		// Lit in the drawing behind the sheet while it is due.
		drawn:
			place !== null && own.some((r) => r.status.due)
				? [{ id: part.id, drawn: place, status: 'due' as const }]
				: [],
		componentType: typeOf(part.type, part.subtype ?? null),
		rules: own,
		stock: stockFor(part, parts),
		children: buildSubtree(part.id, parts, rules, user.unit_system, new Date()),
		kind
	};
};
