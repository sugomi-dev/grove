import { $, execa, execaNode } from 'execa';
import spawn from 'nano-spawn';

await $`rimraf dist`;
await execa('tsx', ['scripts/build.ts']);
await execaNode('scripts/node-task.js');
await spawn('wait-on', ['tcp:5432']);
