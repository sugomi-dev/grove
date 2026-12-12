module.exports = {
  apps: [
    { name: "api", script: "./dist/server.js" },
    { name: "worker", script: "worker.js", cwd: "jobs" },
  ],
};
