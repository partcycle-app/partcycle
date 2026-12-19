import { error } from '@sveltejs/kit';
import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import { buildSubtree } from '#lib/bike.js';
import { buildHistory } from '#lib/part.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch, params, parent }) => {
	const path = { id: params.id };
	const [part, rules, services, measurements, mounts, bikes, parts] = await Promise.all([
		api.GET('/v1/components/{id}', { fetch, params: { path } }),
		// All rules: the part's own and those of the parts mounted on it.
		allPages(() => api.GET('/v1/service-rules', { fetch })),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/services', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/measurements', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/mounts', {
				fetch,
				params: { path, query: { limit: 200, cursor } }
			})
		),
		// Names for the mount history and the bike the part sits on.
		allPages((cursor) =>
			api.GET('/v1/bikes', { fetch, params: { query: { limit: 200, cursor } } })
		),
		allPages((cursor) =>
			api.GET('/v1/components', { fetch, params: { query: { limit: 200, cursor } } })
		)
	]);
	if (part.data === undefined) {
		const problem = problemOf(part);
		error(problem.status === 404 ? 404 : 500, problem.detail ?? problem.title);
	}

	const bikeById = new Map(bikes.map((b) => [b.id, b]));
	const partById = new Map(parts.map((p) => [p.id, p]));
	const nameOf = (id: string): string =>
		bikeById.get(id)?.name ?? partById.get(id)?.name ?? 'a removed part';

	// Walk up the mount tree to the bike (a tire hangs on a wheel on a bike).
	let bike = null;
	let current = part.data.mount?.parent_id;
	for (let depth = 0; depth < 16 && current !== undefined; depth += 1) {
		bike = bikeById.get(current) ?? null;
		if (bike !== null) {
			break;
		}
		current = partById.get(current)?.mount?.parent_id;
	}

	const { user } = await parent();
	const now = new Date();
	return {
		part: part.data,
		children: buildSubtree(part.data.id, parts, rules, user.unit_system, now),
		bike: bike === null ? null : { id: bike.id, name: bike.name },
		rules: rules.filter((r) => r.component_id === params.id),
		history: buildHistory(services, measurements, mounts, nameOf, now)
	};
};
