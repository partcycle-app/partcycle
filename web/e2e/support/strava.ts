/**
 * A minimal Strava bulk export: activities.csv and bikes.csv in a ZIP, in
 * the English layout Strava uses today (the server tests cover the rest).
 */
import type { Page } from '@playwright/test';

/** A browser that cannot read the export itself, so that the ZIP is uploaded. */
export async function withoutWorkers(page: Page): Promise<void> {
	await page.addInitScript(() => {
		Reflect.deleteProperty(window, 'Worker');
	});
}

const header =
	'Activity ID,Activity Date,Activity Name,Activity Type,Activity Description,Elapsed Time,Distance,Max Heart Rate,Relative Effort,Commute,Activity Private Note,Activity Gear,Filename,Athlete Weight,Bike Weight,Elapsed Time,Moving Time,Distance,Max Speed,Average Speed,Elevation Gain,Elevation Loss,Bike,Gear';

export interface StravaRide {
	id: number;
	/** As Strava writes it, in UTC: "Sep 1, 2024, 8:00:00 AM". */
	date: string;
	gear: string;
	minutes: number;
	km: number;
}

function activitiesCsv(rides: StravaRide[]): string {
	const rows = rides.map((r) => {
		const moving = r.minutes * 60;
		return `${String(r.id)},"${r.date}",Ride ${String(r.id)},Ride,,${String(moving)},${r.km.toFixed(2)},,,false,,${r.gear},,,,${String(moving)}.0,${String(moving)}.0,${String(r.km * 1000)},,,100,,,`;
	});
	return `${header}\n${rows.join('\n')}\n`;
}

/** A ZIP of the export, its files stored uncompressed. */
export function stravaExport(rides: StravaRide[], bikes: string[]): Buffer {
	const bikesCsv = `Bike Name,Bike Brand,Bike Model,Bike Default Sport Types\n${bikes.map((b) => `${b},,,`).join('\n')}\n`;
	return zip([
		['export_1/activities.csv', activitiesCsv(rides)],
		['export_1/bikes.csv', bikesCsv]
	]);
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
	let c = n;
	for (let k = 0; k < 8; k++) {
		c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
	}
	return c >>> 0;
});

function crc32(data: Buffer): number {
	let crc = 0xffffffff;
	for (const byte of data) {
		crc = (crcTable[(crc ^ byte) & 0xff] ?? 0) ^ (crc >>> 8);
	}
	return (crc ^ 0xffffffff) >>> 0;
}

/** Writes a ZIP with the "stored" method: enough for a test fixture. */
function zip(files: [string, string][]): Buffer {
	const locals: Buffer[] = [];
	const centrals: Buffer[] = [];
	let offset = 0;
	for (const [name, text] of files) {
		const nameBytes = Buffer.from(name);
		const data = Buffer.from(text);
		const crc = crc32(data);
		const local = Buffer.alloc(30);
		local.writeUInt32LE(0x04034b50, 0);
		local.writeUInt16LE(20, 4);
		local.writeUInt32LE(crc, 14);
		local.writeUInt32LE(data.length, 18);
		local.writeUInt32LE(data.length, 22);
		local.writeUInt16LE(nameBytes.length, 26);
		locals.push(local, nameBytes, data);

		const central = Buffer.alloc(46);
		central.writeUInt32LE(0x02014b50, 0);
		central.writeUInt16LE(20, 4);
		central.writeUInt16LE(20, 6);
		central.writeUInt32LE(crc, 16);
		central.writeUInt32LE(data.length, 20);
		central.writeUInt32LE(data.length, 24);
		central.writeUInt16LE(nameBytes.length, 28);
		central.writeUInt32LE(offset, 42);
		centrals.push(central, nameBytes);
		offset += local.length + nameBytes.length + data.length;
	}
	const centralSize = centrals.reduce((n, b) => n + b.length, 0);
	const end = Buffer.alloc(22);
	end.writeUInt32LE(0x06054b50, 0);
	end.writeUInt16LE(files.length, 8);
	end.writeUInt16LE(files.length, 10);
	end.writeUInt32LE(centralSize, 12);
	end.writeUInt32LE(offset, 16);
	return Buffer.concat([...locals, ...centrals, end]);
}
