import type { Status } from '#lib/service/status.js';

export const statusLabels: Record<Status, string> = { ok: 'OK', soon: 'Soon', due: 'Due' };
