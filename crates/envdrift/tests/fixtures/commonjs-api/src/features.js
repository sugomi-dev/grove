function enabled(name) {
  return process.env[`FEATURE_${name}`] === 'true';
}

module.exports = { enabled };
