import { mountAbout } from './about';
import { bootDaily, inTauri } from './daily';
import { publish } from './ipc';
import { mountRender } from './render';
import { mountThesaurus } from './thesaurus';

mountRender();
mountThesaurus();
mountAbout();

if (!inTauri()) {
  void bootDaily().then(publish).catch((err: unknown) => {
    const app = document.getElementById('app');
    const message = err instanceof Error ? err.message : 'Could not load the puzzle.';
    if (app) app.textContent = message;
  });
}
