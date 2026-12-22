/**
 * A GPX track heading east at a steady speed, one point every 10 seconds,
 * as a bike computer would record it.
 */
export function gpxRide(options: {
	start: Date;
	minutes: number;
	kmh: number;
	name: string;
}): string {
	const { start, minutes, kmh, name } = options;
	const step = 10;
	const metresPerStep = (kmh / 3.6) * step;
	// Metres per degree of longitude at 48° N.
	const metresPerDegree = 111_320 * Math.cos((48 * Math.PI) / 180);
	const points: string[] = [];
	for (let i = 0; i <= (minutes * 60) / step; i++) {
		const time = new Date(start.getTime() + i * step * 1000).toISOString();
		const lon = (11 + (i * metresPerStep) / metresPerDegree).toFixed(6);
		const ele = (500 + 20 * Math.sin(i / 30)).toFixed(1);
		points.push(
			`<trkpt lat="48.000000" lon="${lon}"><ele>${ele}</ele><time>${time}</time></trkpt>`
		);
	}
	return `<?xml version="1.0" encoding="UTF-8"?>
<gpx version="1.1" creator="flint-e2e" xmlns="http://www.topografix.com/GPX/1/1">
<trk><name>${name}</name><type>cycling</type><trkseg>
${points.join('\n')}
</trkseg></trk>
</gpx>
`;
}
