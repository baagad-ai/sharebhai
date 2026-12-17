import { Bhai, BHAI_LABEL, Button } from "../ui";
import { Body, Center, Foot, Heading, HTTPS_CHIP, Lead, Screen } from "./Shell";

export function SecureDone({ name, onDone }: { name: string; onDone: () => void }) {
  return (
    <Screen face="happy" label={`Connected as ${name}`} chip={HTTPS_CHIP}>
      <Body>
        <Center top="done">
          <Bhai state="happy" size={120} label={BHAI_LABEL.happy} />
          <Heading>This phone is secured</Heading>
          <Lead>Your PC's own certificate protects everything you send. Paste works from the clipboard now.</Lead>
        </Center>
        <Foot>
          <Button size="touch" variant="primary" wide onClick={onDone}>
            Done
          </Button>
        </Foot>
      </Body>
    </Screen>
  );
}
