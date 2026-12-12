const path = require("path");
const { Worker } = require("@temporalio/worker");

Worker.create({ workflowsPath: path.join(__dirname, "workflows"), taskQueue: "q" });
