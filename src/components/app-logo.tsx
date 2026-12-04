import { cn } from "@/lib/utils";

type AppLogoProps = {
  className?: string;
};

export function AppLogo({ className }: AppLogoProps) {
  return (
    <img
      src="/logo.png"
      alt="LinuxDevStackBox"
      width={32}
      height={32}
      className={cn("h-8 w-8 object-contain", className)}
    />
  );
}
