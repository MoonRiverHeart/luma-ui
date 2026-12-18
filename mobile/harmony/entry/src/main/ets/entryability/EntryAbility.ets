import { UIAbility } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';

export default class EntryAbility extends UIAbility {
  onWindowStageCreate(stage: window.WindowStage): void {
    const main = stage.getMainWindowSync();
    // Start the UI immediately. Some window modes reject individual bar options.
    stage.loadContent('pages/Index').then(() => {
      main.setWindowBackgroundColor('#F5F6FA');
    }).catch(() => console.warn('Unable to configure the Luma window'));
    main.setWindowLayoutFullScreen(true).catch(() => console.warn('Edge-to-edge unavailable'));
    main.setWindowSystemBarEnable(['status']).catch(() => console.warn('System bars unchanged'));
    main.setSpecificSystemBarEnabled('navigationIndicator', false)
      .catch(() => console.warn('Navigation indicator unchanged'));
  }
}
