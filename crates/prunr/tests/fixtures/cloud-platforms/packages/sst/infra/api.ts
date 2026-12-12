const api = new sst.aws.ApiGatewayV2("Api");
api.route("GET /", "src/api.handler");
const queue = new sst.aws.Queue("Queue");
queue.subscribe("src/queue.handler");
