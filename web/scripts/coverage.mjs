import { spawnSync } from 'node:child_process';

const run = (file, args, env = process.env) => {
  const result = spawnSync(process.execPath, [file, ...args], { stdio: 'inherit', env });
  if (result.error) throw result.error;
  return result.status ?? 1;
};

const build = mode => run('node_modules/vite/bin/vite.js', ['build', '--mode', mode]);
if (build('coverage') !== 0) process.exit(1);
try {
  process.exitCode = run('node_modules/@playwright/test/cli.js', ['test'], {
    ...process.env, SIGHASHLAB_BROWSER_COVERAGE: '1',
  });
} finally {
  if (build('production') !== 0) process.exitCode = 1;
}
