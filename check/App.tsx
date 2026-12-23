// A small use of the icon module, for `nsh test`: it sets the bytes of an
// image, and says what a refusal says.
import { mount, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { AppIcon } from "nsh-appicon";

function App() {
  const line = signal("icon: as packaged");

  const set = async (image: Uint8Array): Promise<void> => {
    try {
      await AppIcon.set(image);
      line.set("icon: set");
    } catch (error) {
      line.set(`refused: ${error instanceof Error ? error.message : String(error)}`);
    }
  };

  return (
    <View style={{ flex: 1, gap: 8, padding: 16 }}>
      <Text>{line()}</Text>
      <Text onPress={() => void set(new Uint8Array([1, 2, 3]))}>Set icon</Text>
      <Text onPress={() => void set(new Uint8Array())}>Set nothing</Text>
    </View>
  );
}

mount(() => <Window id="main">{App}</Window>);
