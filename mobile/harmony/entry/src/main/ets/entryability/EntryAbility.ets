import { UIAbility } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';

export default class EntryAbility extends UIAbility {
  onWindowStageCreate(stage: window.WindowStage): void {
    this.loadFullscreen(stage);
  }

  private async loadFullscreen(stage: window.WindowStage): Promise<void> {
    try {
      const main = stage.getMainWindowSync();
      await main.setWindowLayoutFullScreen(true);
      await main.setWindowSystemBarEnable([]);
      await main.setSpecificSystemBarEnabled('navigationIndicator', false);
    } catch {
      // Some window modes keep their system bars. Still show the application.
      console.warn('Fullscreen unavailable in this window mode');
    }
    stage.loadContent('pages/Index');
  }
}
