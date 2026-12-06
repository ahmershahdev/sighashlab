import { readFile, readdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { CoverageReport } from 'monocart-coverage-reports';

export default async function report() {
  const directory = resolve('test-results');
  const files = await readdir(directory, { recursive: true });
  const report = new CoverageReport({
    name: 'SighashLab browser source coverage',
    outputDir: 'coverage',
    reports: ['v8', 'console-summary', 'json'],
    sourceFilter: file => /(^|\/)src\/(main\.tsx|ByteMap\.tsx|signedExample\.ts)$/.test(file),
  });
  for (const file of files.filter(file => file.endsWith('browser-coverage.json'))) {
    await report.add(JSON.parse(await readFile(join(directory, file), 'utf8')));
  }
  const result = await report.generate();
  if (!result?.files.length) throw new Error('No application source coverage was recorded');
  const incomplete = Object.entries(result.summary)
    .filter(([, { covered, total }]) => !total || covered !== total)
    .map(([metric, { covered, total }]) => `${metric} ${covered}/${total}`);
  if (incomplete.length) {
    throw new Error(`Expected full application coverage. Incomplete metrics: ${incomplete.join(', ')}`);
  }
}
