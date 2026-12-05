import { cn } from "@/lib/utils";

type AppLogoProps = {
  className?: string;
};

export function AppLogo({ className }: AppLogoProps) {
  return (
    <img
      src="/logo.png"
      alt="LinuxDevStackBox"
      width={48}
      height={48}
      className={cn("h-8 w-8 rounded-xl object-contain", className)}
    />
  );
}
