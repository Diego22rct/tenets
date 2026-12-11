import { Component } from '@angular/core';
import { BehaviorSubject } from 'rxjs';

@Component({ selector: 'app-root', template: '' })
export class AppComponent {
  state = new BehaviorSubject(0);
  reset() { return new BehaviorSubject(1); }
}
