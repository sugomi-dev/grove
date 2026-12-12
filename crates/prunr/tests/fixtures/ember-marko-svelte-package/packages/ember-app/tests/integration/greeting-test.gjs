import { module, test } from "qunit";
import Greeting from "ember-app/components/greeting";

module("greeting", () => {
  test("renders", (assert) => assert.ok(Greeting));
});
