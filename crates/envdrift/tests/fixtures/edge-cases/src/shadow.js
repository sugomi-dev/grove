function withEnv(process) {
  return process.env.NOT_THE_GLOBAL;
}

process.env.WRITTEN = 'yes';
delete process.env.REMOVED;
if (process.env.hasOwnProperty('CHECKED')) {
  process.env.COUNT++;
}

module.exports = withEnv;
