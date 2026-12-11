class Dep { run() {} }
class Service {
  exec() {
    const d = new Dep();
    d.run();
  }
}
console.log(Service);
