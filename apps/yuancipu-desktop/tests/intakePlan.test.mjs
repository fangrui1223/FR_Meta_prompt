import test from "node:test";
import assert from "node:assert/strict";
import { intakeShots, initialIntakeTotal, explicitIntakeShot, reconcileIntakeAssignments, reconcileIntakePlan, intakeShotProblems } from "../src/intakePlan.ts";

const images = (...names) => names.map((name, index) => ({id:String(index), name}));
test("single random/date-named output gets 01 without filename preparation", () => {
  for(const name of ["2026-09-28-174500.png", "截图 2026-09-28 17.28.png", "ComfyUI_00028_.png", "28-result.png", "成片.png"]) {
    const list=images(name), assignment=reconcileIntakeAssignments(list,intakeShots(1),{});
    assert.equal(assignment["0"],"01"); assert.deepEqual(intakeShotProblems(list,1,assignment,["01"]),[]);
  }
});
test("only explicit shot prefixes are hints, date digits are not", () => {
  assert.equal(explicitIntakeShot("2026-09-28.png"),null);
  assert.equal(explicitIntakeShot("photo-09-28.png"),null);
  assert.equal(explicitIntakeShot("01-front.png"),"01");
  assert.equal(explicitIntakeShot("shot_02.png"),"02");
  assert.equal(explicitIntakeShot("A03.png"),"03");
  assert.equal(explicitIntakeShot("prompt-11.md"),"11");
  assert.equal(explicitIntakeShot("09-September-2026.png"),null);
  assert.equal(explicitIntakeShot("28 Sep 2026.png"),null);
  assert.equal(explicitIntakeShot("28 Sept 2026.png"),null);
});
test("date filename in an eight or nine output plan remains 01", () => {
  for (const count of [8,9]) assert.deepEqual(reconcileIntakeAssignments(images("图片 - 2026-09-28.png"),intakeShots(count),{}),{"0":"01"});
});
test("explicit numbered file reserves its hint before ordinary filename gets a free number", () => {
  assert.deepEqual(reconcileIntakeAssignments(images("random.png","01-front.png"),intakeShots(2),{}),{"0":"02","1":"01"});
});
test("TOPFIT single contract expands on actual multiple results and repairs old auto 01s", () => {
  const list=images("one.png","two.png","three.png");
  const total=initialIntakeTotal(1,list.length); assert.equal(total,3);
  assert.deepEqual(reconcileIntakeAssignments(list,intakeShots(total),{"0":"01","1":"01","2":"01"}),{"0":"01","1":"02","2":"03"});
});
test("no configured count, second upload repairs transitional empty and duplicate assignments", () => {
  const list=images("first.png","second.png"), range=intakeShots(initialIntakeTotal(null,2));
  assert.deepEqual(reconcileIntakeAssignments(list,range,{"0":"01","1":""}),{"0":"01","1":"02"});
  assert.deepEqual(reconcileIntakeAssignments(list,range,{"0":"01","1":"01"}),{"0":"01","1":"02"});
});
test("valid user choices survive append and invalid manual choices remain explainable", () => {
  const list=images("a.png","b.png","c.png");
  const next=reconcileIntakeAssignments(list,intakeShots(3),{"0":"03","1":"01"},new Set(["0"]));
  assert.deepEqual(next,{"0":"03","1":"01","2":"02"});
  const invalid=reconcileIntakeAssignments(images("a.png"),intakeShots(1),{"0":"03"},new Set(["0"]));
  assert.equal(invalid["0"],"03"); assert.match(intakeShotProblems(images("a.png"),1,invalid,["01"])[0],/超出/);
});
test("manual duplicate stays blocked until user resolves it", () => {
  const list=images("a.png","b.png"), next=reconcileIntakeAssignments(list,intakeShots(2),{"0":"01","1":"01"},new Set(["0","1"]));
  assert.deepEqual(next,{"0":"01","1":"01"}); assert.ok(intakeShotProblems(list,2,next,["01","02"]).some(text=>text.includes("重复")));
});
test("full plan expands, explicit partial and empty plans remain explicit", () => {
  assert.deepEqual(reconcileIntakePlan(["01"],["01"],["01","02"]),["01","02"]);
  assert.deepEqual(reconcileIntakePlan(["01","02"],["02"],["01","02","03"]),["02"]);
  assert.deepEqual(reconcileIntakePlan(["01","02"],[],["01"]),[]);
  assert.deepEqual(reconcileIntakePlan(["01","02"],["02"],[]),["02"]);
  assert.deepEqual(reconcileIntakePlan(["01","02"],["02"],["01","02"]),["02"]);
});
test("blockers identify empty plan, missing images and unplanned outputs", () => {
  assert.match(intakeShotProblems([],1,{},["01"])[0],/还没有生成图/);
  assert.ok(intakeShotProblems(images("a.png"),1,{"0":"01"},[]).some(text=>text.includes("计划为空")));
  assert.ok(intakeShotProblems(images("a.png"),2,{"0":"02"},["01"]).some(text=>text.includes("02 未列入")));
});
